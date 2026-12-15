use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use image::ImageFormat;

// Returns decodable images in dir, other files and subdirectories are skipped
pub fn get_files(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_file() && readable(&path) {
            files.push(path);
        }
    }
    Ok(files)
}

fn readable(path: &Path) -> bool {
    ImageFormat::from_path(path).is_ok_and(|f| f.reading_enabled())
}
