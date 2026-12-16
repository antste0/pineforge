use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use image::ImageFormat;

use crate::cli::Args;
use crate::palette::Palette;
use crate::process::output_suffix;

// Every file to transform, with input directories replaced by their images
// Errors come back instead of exiting, so the checks can be unit tested
pub fn collect(args: &Args) -> Result<Vec<PathBuf>, String> {
    let mut files = Vec::new();
    for path in &args.input {
        if path.is_dir() {
            let found = get_files(path, args.recursive)
                .map_err(|e| format!("failed to read {}: {e}", path.display()))?;
            // a typo leading to the wrong directory would otherwise end in a silent success
            if found.is_empty() {
                eprintln!("warning: no images to transform in {}", path.display());
            }
            files.extend(found);
        } else {
            // a path that doesn't exist stays on the list, so it fails with the same error as an unreadable file
            files.push(path.clone());
        }
    }
    check_collisions(args, &files)?;
    Ok(files)
}

// Files with the same name from different directories would land on the same path in the --output directory
// Checked before anything is written so one result doesn't silently replace another
fn check_collisions(args: &Args, files: &[PathBuf]) -> Result<(), String> {
    let mut seen: HashMap<PathBuf, &Path> = HashMap::new();
    for file in files {
        let target = args.target(file);
        if let Some(prev) = seen.get(&target) {
            return Err(format!(
                "{} and {} would both be written to {}",
                prev.display(),
                file.display(),
                target.display()
            ));
        }
        seen.insert(target, file);
    }
    Ok(())
}

// Returns decodable images in dir, other files and outputs of earlier runs are skipped
// Subdirectories are searched only when recursive, otherwise skipped
fn get_files(dir: &Path, recursive: bool) -> io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        // file_type doesn't follow links, so a link to a parent directory can't loop forever
        if entry.file_type()?.is_dir() {
            if recursive {
                files.extend(get_files(&path, true)?);
            }
            continue;
        }
        if !path.is_file() || !readable(&path) {
            continue;
        }
        if processed(&path) {
            println!("Skipping {} (output of an earlier run)", path.display());
        } else {
            files.push(path);
        }
    }
    Ok(files)
}

fn readable(path: &Path) -> bool {
    ImageFormat::from_path(path).is_ok_and(|f| f.reading_enabled())
}

// Without this a rerun would process image again
fn processed(path: &Path) -> bool {
    let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
        return false;
    };
    std::iter::once(None)
        .chain(Palette::ALL.map(Some))
        .any(|v| stem.ends_with(&output_suffix(v)))
}

#[cfg(test)]
mod tests;
