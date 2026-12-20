use image::{DynamicImage, Rgb, RgbImage, Rgba, RgbaImage};

use super::*;

fn sample_rgb() -> RgbImage {
    RgbImage::from_fn(7, 5, |x, y| {
        Rgb([x as u8 * 30, y as u8 * 50, (x * y) as u8])
    })
}

#[test]
fn rgb_to_rgba_matches_image_conversion() {
    let rgb = sample_rgb();
    let expected = DynamicImage::ImageRgb8(rgb.clone()).into_rgba8();
    assert_eq!(rgb_to_rgba_in_place(rgb), expected);
}

#[test]
fn rgba_to_rgb_matches_image_conversion() {
    let rgba = RgbaImage::from_fn(7, 5, |x, y| {
        Rgba([
            x as u8 * 30,
            y as u8 * 50,
            (x * y) as u8,
            (x + y) as u8 * 20,
        ])
    });
    let expected = DynamicImage::ImageRgba8(rgba.clone()).into_rgb8();
    assert_eq!(rgba_to_rgb_in_place(rgba), expected);
}

#[test]
fn round_trip_keeps_pixels() {
    let rgb = sample_rgb();
    assert_eq!(rgba_to_rgb_in_place(rgb_to_rgba_in_place(rgb.clone())), rgb);
}

#[test]
fn empty_image_converts() {
    let rgb = RgbImage::new(0, 0);
    assert_eq!(rgb_to_rgba_in_place(rgb).dimensions(), (0, 0));
}

const PIXELS: u64 = 27_280_000;
const DITHER: Method = Method::Quantize { dither: true };
const SOFT: Method = Method::Soft {
    softness: 1.0,
    mix: Mix {
        strength: 0.7,
        keep_lightness: false,
    },
};

fn needed(color: ColorType, palettes: u64, jobs: u64, method: Method, output: &str) -> u64 {
    let decoded = PIXELS * u64::from(color.bytes_per_pixel());
    memory_needed(
        decoded,
        PIXELS,
        palettes,
        jobs,
        color,
        method,
        Path::new(output),
    )
}

#[test]
fn rgb8_to_jpeg_needs_one_rgba_buffer() {
    // Every phase works inside the same buffer, so nothing is added on top of it
    assert_eq!(needed(ColorType::Rgb8, 1, 1, DITHER, "out.jpg"), PIXELS * 4);
}

#[test]
fn rgb8_loads_with_less_than_other_formats() {
    // With JPEG output the load is the peak, PNG output peaks while encoding regardless of the input format
    let rgb8 = needed(ColorType::Rgb8, 1, 1, DITHER, "out.jpg");
    assert!(rgb8 < needed(ColorType::Rgba8, 1, 1, DITHER, "out.jpg"));
    assert!(rgb8 < needed(ColorType::Rgb16, 1, 1, DITHER, "out.jpg"));
}

#[test]
fn keeping_alpha_needs_more_than_dropping_it() {
    let kept = needed(ColorType::Rgba8, 1, 1, SOFT, "out.png");
    assert!(needed(ColorType::Rgba8, 1, 1, SOFT, "out.jpg") < kept);
    assert!(needed(ColorType::Rgb8, 1, 1, SOFT, "out.png") < kept);
}

#[test]
fn all_counts_only_palettes_running_at_once() {
    let one = needed(ColorType::Rgb8, 3, 1, SOFT, "out.png");
    let three = needed(ColorType::Rgb8, 3, 3, SOFT, "out.png");
    assert!(one < three);
    // More jobs than palettes can't run more palettes
    assert_eq!(needed(ColorType::Rgb8, 3, 8, SOFT, "out.png"), three);
}

#[test]
fn all_keeps_the_original_next_to_the_runs() {
    let single = needed(ColorType::Rgb8, 1, 1, SOFT, "out.png");
    let all = needed(ColorType::Rgb8, 3, 1, SOFT, "out.png");
    assert_eq!(all, single + PIXELS * 3);
}
