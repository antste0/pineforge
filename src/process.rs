use std::path::Path;

use image::{ColorType, DynamicImage, ImageFormat, RgbImage, RgbaImage};
use rayon::prelude::*;

use crate::color::map_colors;
use crate::dither::dither;
use crate::filter::{Mix, soft_map};
use crate::palette::{Palette, PaletteEntry};

// Quantize limits the output to palette colors, Soft only tints the image toward them
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Method {
    Quantize { dither: bool },
    Soft { softness: f32, mix: Mix },
}

// Single source of output names, input directories use it to skip earlier outputs
// None marks a single palette run, whose name doesn't include the palette
pub fn output_suffix(variant: Option<&Palette>) -> String {
    match variant {
        None => "_rosepine".into(),
        Some(p) => format!("_rosepine_{}", p.suffix),
    }
}

// Inserts the variant suffix before the extension
pub fn suffixed_name(path: &Path, variant: Option<&Palette>) -> String {
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("output");
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("png");
    format!("{stem}{}.{ext}", output_suffix(variant))
}

// Takes the image by value so the decoded original is freed right after conversion
pub fn process_single_palette(
    img: DynamicImage,
    method: Method,
    palette: &[PaletteEntry],
    output: &Path,
) -> Result<(), String> {
    // Checked before conversion, since RGBA8 always has an alpha channel
    let has_alpha = img.color().has_alpha();
    let rgba = match img {
        // Color JPEGs decode to RGB8, so the common case avoids a second buffer
        DynamicImage::ImageRgb8(rgb) => rgb_to_rgba_in_place(rgb),
        // No copy when the input is already RGBA8
        other => other.into_rgba8(),
    };
    transform_and_save(rgba, has_alpha, method, palette, output)
}

pub fn process_all(
    img: DynamicImage,
    method: Method,
    output: &Path,
    in_flight: usize,
) -> Result<(), String> {
    let has_alpha = img.color().has_alpha();
    // Dithering is sequential within an image, so palettes run in parallel instead
    // They share the rayon pool, which --jobs also limits
    // A thread waiting on pixel work can steal another palette, so the pool size alone doesn't cap how many run at once
    // Batches of in_flight palettes do, which is the bound the memory permits rely on
    // A started palette always finishes, an error only cancels those not yet started
    Palette::all().chunks(in_flight).try_for_each(|batch| {
        batch.par_iter().try_for_each(|variant| {
            let path = output.with_file_name(suffixed_name(output, Some(variant)));
            // Converting per run keeps the original, usually smaller than RGBA8, as the shared copy
            transform_and_save(img.to_rgba8(), has_alpha, method, &variant.entries(), &path)
        })
    })
}

fn transform_and_save(
    mut img: RgbaImage,
    has_alpha: bool,
    method: Method,
    palette: &[PaletteEntry],
    output: &Path,
) -> Result<(), String> {
    match method {
        Method::Quantize { dither: true } => dither(&mut img, palette),
        Method::Quantize { dither: false } => map_colors(&mut img, palette),
        Method::Soft { softness, mix } => soft_map(&mut img, palette, softness, mix),
    }

    // Drop alpha when the format can't store it or the input had none
    if has_alpha && !is_jpeg(output) {
        img.save(output)
    } else {
        rgba_to_rgb_in_place(img).save(output)
    }
    .map_err(|e| format!("failed to save {}: {e}", output.display()))?;
    println!("Saved to {}", output.display());
    Ok(())
}

// Growing the buffer reallocates in place for large images, so the peak is the RGBA size, not RGB plus RGBA
fn rgb_to_rgba_in_place(img: RgbImage) -> RgbaImage {
    let (w, h) = img.dimensions();
    let mut buf = img.into_raw();
    let n = buf.len() / 3;
    buf.resize(n * 4, 255);
    // Back to front, so every write lands past the pixels still to be read
    for i in (0..n).rev() {
        buf.copy_within(i * 3..i * 3 + 3, i * 4);
        buf[i * 4 + 3] = 255;
    }
    RgbaImage::from_raw(w, h, buf).expect("buffer holds w * h RGBA pixels")
}

// Shrinking frees the tail, so the RGBA buffer is never copied whole before encoding
fn rgba_to_rgb_in_place(img: RgbaImage) -> RgbImage {
    let (w, h) = img.dimensions();
    let mut buf = img.into_raw();
    let n = buf.len() / 4;
    // Front to back, so every write lands before the pixels still to be read
    for i in 0..n {
        buf.copy_within(i * 4..i * 4 + 3, i * 3);
    }
    buf.truncate(n * 3);
    buf.shrink_to_fit();
    RgbImage::from_raw(w, h, buf).expect("buffer holds w * h RGB pixels")
}

// JPEG can't store alpha, so it has to be dropped before saving
fn is_jpeg(path: &Path) -> bool {
    matches!(ImageFormat::from_path(path), Ok(ImageFormat::Jpeg))
}

// Upper bound on peak memory for one image, taken from the header before decoding
// With --all it covers the original and one palette, each further palette in flight takes palette_memory
pub fn memory_needed(
    decoded: u64,
    pixels: u64,
    all: bool,
    color: ColorType,
    method: Method,
    output: &Path,
) -> u64 {
    let run = palette_memory(pixels, color, method, output);
    if all {
        // The decoded original outlives every run
        decoded + run
    } else {
        // RGB8 grows into RGBA in place, other formats are dropped right after conversion
        let load = if color == ColorType::Rgb8 {
            pixels * 4
        } else {
            decoded + pixels * 4
        };
        load.max(run)
    }
}

// Peak of transforming and saving one palette
pub fn palette_memory(pixels: u64, color: ColorType, method: Method, output: &Path) -> u64 {
    // Transform phase: the RGBA copy plus the method's working buffers
    let transform = pixels * 4
        + match method {
            // The error buffer holds only two rows
            Method::Quantize { dither: true } => 0,
            // 50 MB is the worst case for map_unique_colors
            // With few distinct colors most of the table is never touched
            _ => 50 << 20,
        };
    // Save phase, including the RGBA copy
    // PNG and WebP encoders buffer about 2.5x the raw output, JPEG streams
    let save = match (is_jpeg(output), color.has_alpha()) {
        // RGB is compacted inside the RGBA buffer
        (true, _) => pixels * 4,
        (false, true) => pixels * 14,
        // RGBA is dropped before encoding, leaving RGB plus the encoder
        (false, false) => pixels * 11,
    };
    // Method buffers are released before saving, so the phases don't overlap
    transform.max(save)
}

#[cfg(test)]
mod tests;
