mod bulk;
mod cli;
mod color;
mod dither;
mod filter;
mod memory_budget;
mod palette;
mod process;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use clap::Parser;
use image::{DynamicImage, ImageDecoder, ImageReader};

use cli::Args;
use memory_budget::MemoryBudget;
use palette::Palette;

fn main() {
    let args = Args::parse();

    // pixel work in color.rs and the --all palettes run on the global pool, so --jobs covers them too
    rayon::ThreadPoolBuilder::new()
        .num_threads(args.jobs())
        .build_global()
        .unwrap_or_else(|e| fail(&format!("failed to start threads: {e}")));

    // checked up front so a typo in the path fails before any image is processed
    if let Some(dir) = args.output_dir()
        && !dir.is_dir()
    {
        fail(&format!(
            "output directory {} does not exist",
            dir.display()
        ));
    }

    let files = bulk::collect(&args).unwrap_or_else(|e| fail(&e));

    let failed = transform_all(&args, &files);
    // with many files a single error is easy to miss among the "Saved to" lines
    if failed > 0 && files.len() > 1 {
        fail(&format!("{failed} of {} files failed", files.len()));
    } else if failed > 0 {
        std::process::exit(1);
    }
}

// Dithering runs on one thread per image, so most of the speedup with several files comes from running them side by side
// Returns how many files failed, their errors are already printed
fn transform_all(args: &Args, files: &[PathBuf]) -> usize {
    let budget = MemoryBudget::from_available_memory();
    let next = AtomicUsize::new(0);
    let failed = AtomicUsize::new(0);
    let workers = args.jobs().min(files.len());

    // Plain threads instead of rayon, a rayon thread waiting on pixel work could steal another file and hold two images at once
    thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| {
                while let Some(file) = files.get(next.fetch_add(1, Ordering::Relaxed)) {
                    // A failed file doesn't stop the rest, otherwise which files got saved would depend on thread timing
                    if let Err(e) = transform_single(args, file, &budget) {
                        eprintln!("error: {e}");
                        failed.fetch_add(1, Ordering::Relaxed);
                    }
                }
            });
        }
    });
    failed.into_inner()
}

fn transform_single(args: &Args, input: &Path, budget: &MemoryBudget) -> Result<(), String> {
    let decoder = ImageReader::open(input)
        .map_err(|e| format!("failed to open {}: {e}", input.display()))?
        .into_decoder()
        .map_err(|e| format!("failed to decode {}: {e}", input.display()))?;

    // the header alone gives the size, so memory is reserved before the pixels are loaded
    let (w, h) = decoder.dimensions();
    let pixels = u64::from(w) * u64::from(h);
    let color = decoder.color_type();
    let target = args.target(input);
    let _permit = budget.acquire(process::memory_needed(
        decoder.total_bytes(),
        pixels,
        args.all,
        color,
        args.method(),
        &target,
    ));
    // The permit above covers one palette, further ones run alongside only while memory allows
    // Waiting for them while holding a permit could deadlock two images, so they are only tried
    let extra: Vec<_> = if args.all {
        let run = process::palette_memory(pixels, color, args.method(), &target);
        (1..Palette::all().len().min(args.jobs()))
            .map_while(|_| budget.try_acquire(run))
            .collect()
    } else {
        Vec::new()
    };

    let img = DynamicImage::from_decoder(decoder)
        .map_err(|e| format!("failed to decode {}: {e}", input.display()))?;
    println!("Processing {}", input.display());

    if args.all {
        process::process_all(img, args.method(), &target, 1 + extra.len())
    } else {
        process::process_single_palette(img, args.method(), &args.palette.entries(), &target)
    }
}

// print a plain error instead of a panic message with source locations
pub fn fail(msg: &str) -> ! {
    eprintln!("error: {msg}");
    std::process::exit(1)
}
