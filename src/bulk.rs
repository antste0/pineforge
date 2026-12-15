use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use image::ImageFormat;

use crate::palette::Palette;
use crate::process::output_suffix;

// Returns decodable images in dir, other files, subdirectories and outputs of earlier runs are skipped
pub fn get_files(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if !path.is_file() || !readable(&path) {
            continue;
        }
        // said out loud, an original that happens to have such a name would otherwise vanish without a trace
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

// Without this a rerun would turn a_rosepine.png into a_rosepine_rosepine.png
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
