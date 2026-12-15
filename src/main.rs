mod bulk;
mod cli;
mod color;
mod dither;
mod filter;
mod palette;
mod process;

use std::path::Path;

use clap::Parser;
use image::ImageReader;

use cli::Args;

fn main() {
    let args = Args::parse();

    // checked up front so a typo in the path fails before any image is processed
    if let Some(dir) = args.output_dir()
        && !dir.is_dir()
    {
        fail(&format!(
            "output directory {} does not exist",
            dir.display()
        ));
    }

    if args.bulk {
        let files = bulk::get_files(&args.input)
            .unwrap_or_else(|e| fail(&format!("failed to read {}: {e}", args.input.display())));
        for entry in files {
            transform_single(&args, &entry);
        }
    } else {
        transform_single(&args, &args.input);
    }
}

fn transform_single(args: &Args, input: &Path) {
    let img = ImageReader::open(input)
        .unwrap_or_else(|e| fail(&format!("failed to open {}: {e}", input.display())))
        .decode()
        .unwrap_or_else(|e| fail(&format!("failed to decode {}: {e}", input.display())));
    println!("Processing {}", input.display());

    if args.all {
        process::process_all(&img, args.method(), &args.base_path(input));
    } else {
        process::process_single_palette(
            &img,
            args.method(),
            &args.palette.entries(),
            &args.output_path(input),
        );
    }
}

// print a plain error instead of a panic message with source locations
pub fn fail(msg: &str) -> ! {
    eprintln!("error: {msg}");
    std::process::exit(1)
}
