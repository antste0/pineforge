use std::path::Path;

use image::{DynamicImage, ImageFormat};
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

pub fn process_single_palette(
    img: &DynamicImage,
    method: Method,
    palette: &[PaletteEntry],
    output: &Path,
) -> Result<(), String> {
    // remember whether the original had transparency
    let has_alpha = img.color().has_alpha();
    // normalize every input format to 8-bit RGBA
    let mut img = img.to_rgba8();

    match method {
        Method::Quantize { dither: true } => dither(&mut img, palette),
        Method::Quantize { dither: false } => map_colors(&mut img, palette),
        Method::Soft { softness, mix } => soft_map(&mut img, palette, softness, mix),
    }

    // drop alpha when unsupported/unused
    if has_alpha && !is_jpeg(output) {
        img.save(output)
    } else {
        DynamicImage::ImageRgba8(img).to_rgb8().save(output)
    }
    .map_err(|e| format!("failed to save {}: {e}", output.display()))?;
    println!("Saved to {}", output.display());
    Ok(())
}

pub fn process_all(img: &DynamicImage, method: Method, output: &Path) -> Result<(), String> {
    // dithering is sequential within one image, so the parallelism is across palettes
    // they run on the rayon pool, which --jobs also limits
    // a palette that has started always finishes, an error only stops the ones not started yet
    Palette::ALL.par_iter().try_for_each(|&variant| {
        let path = output.with_file_name(suffixed_name(output, Some(variant)));
        process_single_palette(img, method, &variant.entries(), &path)
    })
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
    // Saving makes an RGB copy (3) unless alpha is kept
    // PNG and WebP encoders also hold about 2.5 times the raw output
    // Both alpha cases come to at most 11 bytes per pixel, so one figure covers inputs with and without alpha
    let save = if is_jpeg(output) {
        pixels * 3
    } else {
        pixels * 11
    };
    // Every palette run holds its RGBA copy (4 bytes per pixel) throughout
    // The rest is freed between transforming and saving, so the peak is the larger of the two phases, not their sum
    decoded + palettes * (pixels * 4 + transform.max(save))
}
