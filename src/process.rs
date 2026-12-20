use std::path::Path;

use image::{DynamicImage, ImageFormat, RgbaImage};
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
pub fn output_suffix(variant: Option<Palette>) -> String {
    match variant {
        None => "_rosepine".into(),
        Some(p) => format!("_rosepine_{}", p.suffix()),
    }
}

// Inserts the variant suffix before the extension
pub fn suffixed_name(path: &Path, variant: Option<Palette>) -> String {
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
    // No copy when the input is already RGBA8
    transform_and_save(img.into_rgba8(), has_alpha, method, palette, output)
}

pub fn process_all(
    img: DynamicImage,
    method: Method,
    output: &Path,
    jobs: usize,
) -> Result<(), String> {
    let has_alpha = img.color().has_alpha();
    // Dithering is sequential within an image, so palettes run in parallel instead
    // They share the rayon pool, which --jobs also limits
    // A thread waiting on pixel work can steal another palette, so the pool size alone doesn't cap how many run at once
    // Batches of jobs palettes do, which is the bound memory_needed relies on
    // A started palette always finishes, an error only cancels those not yet started
    Palette::ALL.chunks(jobs).try_for_each(|batch| {
        batch.par_iter().try_for_each(|&variant| {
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
        // into_rgb8 frees the RGBA buffer before encoding starts
        DynamicImage::ImageRgba8(img).into_rgb8().save(output)
    }
    .map_err(|e| format!("failed to save {}: {e}", output.display()))?;
    println!("Saved to {}", output.display());
    Ok(())
}

// JPEG can't store alpha, so it has to be dropped before saving
fn is_jpeg(path: &Path) -> bool {
    matches!(ImageFormat::from_path(path), Ok(ImageFormat::Jpeg))
}

// Upper bound on peak memory for one image, taken from the header before decoding
pub fn memory_needed(
    decoded: u64,
    pixels: u64,
    palettes: u64,
    jobs: u64,
    has_alpha: bool,
    method: Method,
    output: &Path,
) -> u64 {
    // Transform phase: the RGBA copy plus the method's working buffers
    let transform = pixels * 4
        + match method {
            // The error buffer, three f32 per pixel
            Method::Quantize { dither: true } => pixels * 12,
            // 50 MB is the worst case for map_unique_colors
            // With few distinct colors most of the table is never touched
            _ => 50 << 20,
        };
    // Save phase, including the RGBA copy
    // PNG and WebP encoders buffer about 2.5x the raw output, JPEG streams
    let save = match (is_jpeg(output), has_alpha) {
        (true, _) => pixels * 7,
        (false, true) => pixels * 14,
        // RGBA is dropped before encoding, leaving RGB plus the encoder
        (false, false) => pixels * 11,
    };
    // Method buffers are released before saving, so the phases don't overlap
    // process_all runs at most jobs palettes at once
    let runs = palettes.min(jobs) * transform.max(save);
    if palettes > 1 {
        // The decoded original outlives every run
        decoded + runs
    } else {
        // The decoded original is dropped right after conversion
        (decoded + pixels * 4).max(runs)
    }
}
