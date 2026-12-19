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

// The only place that decides output names, input directories recognise earlier outputs by the same rule
// None is a single palette run, which doesn't say which palette it used
pub fn output_suffix(variant: Option<Palette>) -> String {
    match variant {
        None => "_rosepine".into(),
        Some(p) => format!("_rosepine_{}", p.suffix()),
    }
}

// File name of path with the suffix of variant added before the extension
pub fn suffixed_name(path: &Path, variant: Option<Palette>) -> String {
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("output");
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("png");
    format!("{stem}{}.{ext}", output_suffix(variant))
}

// By value, so the decoded original is freed right after conversion
pub fn process_single_palette(
    img: DynamicImage,
    method: Method,
    palette: &[PaletteEntry],
    output: &Path,
) -> Result<(), String> {
    // remember whether the original had transparency
    let has_alpha = img.color().has_alpha();
    // no copy when the input is already RGBA8
    transform_and_save(img.into_rgba8(), has_alpha, method, palette, output)
}

pub fn process_all(img: DynamicImage, method: Method, output: &Path) -> Result<(), String> {
    let has_alpha = img.color().has_alpha();
    // Runs copy the RGBA8 form, the original is dropped here
    let base = img.into_rgba8();
    // dithering is sequential within one image, so the parallelism is across palettes
    // they run on the rayon pool, which --jobs also limits
    // a palette that has started always finishes, an error only stops the ones not started yet
    Palette::ALL.par_iter().try_for_each(|&variant| {
        let path = output.with_file_name(suffixed_name(output, Some(variant)));
        transform_and_save(base.clone(), has_alpha, method, &variant.entries(), &path)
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

    // drop alpha when unsupported/unused
    if has_alpha && !is_jpeg(output) {
        img.save(output)
    } else {
        // Bound first, so the RGBA buffer is freed before the encoder allocates
        let rgb = DynamicImage::ImageRgba8(img).into_rgb8();
        rgb.save(output)
    }
    .map_err(|e| format!("failed to save {}: {e}", output.display()))?;
    println!("Saved to {}", output.display());
    Ok(())
}

// JPEG can't store alpha, so it has to be dropped before saving
fn is_jpeg(path: &Path) -> bool {
    matches!(ImageFormat::from_path(path), Ok(ImageFormat::Jpeg))
}

// Peak memory of one image, from its header, before it's decoded
pub fn memory_needed(
    decoded: u64,
    pixels: u64,
    palettes: u64,
    has_alpha: bool,
    method: Method,
    output: &Path,
) -> u64 {
    let transform = match method {
        // the error buffer, three f32 per pixel
        Method::Quantize { dither: true } => pixels * 12,
        // The 50 MB of map_unique_colors is its worst case
        // With few distinct colors most of the table stays untouched
        _ => 50 << 20,
    };
    // Relative to the run's RGBA copy (4 bytes per pixel), even where saving frees it first
    // PNG and WebP encoders hold about 2.5 times the raw output
    let save = if has_alpha && !is_jpeg(output) {
        // The encoder works straight from RGBA, 2.5 * 4
        pixels * 10
    } else if is_jpeg(output) {
        // The peak is the conversion, while the RGB copy (3) still sits next to the RGBA
        pixels * 3
    } else {
        // RGBA is freed before encoding, which then holds RGB plus its encoder, 3 + 7.5 = 10.5, so 6.5 above the 4, rounded up
        pixels * 7
    };
    // Every palette run holds its RGBA copy (4 bytes per pixel) while transforming
    // The rest is freed between transforming and saving, so the peak is the larger of the two phases, not their sum
    let runs = palettes * (pixels * 4 + transform.max(save));
    // Several runs copy from a base that lives until the last one starts
    let base = if palettes > 1 { pixels * 4 } else { 0 };
    // The decoded original only lives during conversion
    (decoded + pixels * 4).max(base + runs)
}
