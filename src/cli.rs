use std::ffi::OsStr;
use std::num::NonZeroUsize;
use std::path::{MAIN_SEPARATOR, Path, PathBuf};

use clap::builder::{PossibleValue, PossibleValuesParser, TypedValueParser};
use clap::{ArgAction, Parser};

use crate::filter::Mix;
use crate::palette::Palette;
use crate::process::{Method, suffixed_name};

#[derive(Parser, Debug)]
#[command(version, about = "Transform any image to fit the Rose Pine palette")]
pub struct Args {
    /// Images to transform, a directory stands for every image directly in it (or below it with --recursive)
    #[arg(short, long, value_name = "file", num_args = 1.., required = true)]
    pub input: Vec<PathBuf>,

    /// Output file, or a directory to write into (an existing one or a path ending with /, always a directory with several inputs or an input directory)
    #[arg(short, long, value_name = "path")]
    pub output: Option<PathBuf>,

    /// Palette variant to map colors to
    #[arg(short, long, default_value = Palette::DEFAULT, value_parser = palette_parser())]
    pub palette: &'static Palette,

    /// Replace every pixel with a palette color instead of tinting the image toward the palette
    #[arg(long = "no-soft", action = ArgAction::SetFalse)]
    pub soft: bool,

    /// Replace every pixel with a palette color without Floyd-Steinberg dithering, implies --no-soft (better for flat graphics, logos, pixel art)
    // Only replacing pixels makes color bands, while tinting has nothing for dithering to hide
    // So turning dithering off only makes sense together with --no-soft
    #[arg(long = "no-dither", action = ArgAction::SetFalse)]
    pub dither: bool,

    /// Generate every palette variant, named <name>_rosepine_<main|moon|dawn>.<ext>
    #[arg(long, conflicts_with = "palette")]
    pub all: bool,

    /// How far the colors move toward the palette, 0 keeps the original
    #[arg(long, value_name = "0-1", default_value_t = 0.7, value_parser = parse_strength, conflicts_with_all = ["soft", "dither"])]
    pub strength: f32,

    /// How many palette colors get blended, small values stick to the nearest one
    #[arg(long, value_name = "n", default_value_t = 0.02, value_parser = parse_softness, conflicts_with_all = ["soft", "dither"])]
    pub softness: f32,

    /// Keep the original brightness, only hue and saturation change
    #[arg(long, conflicts_with_all = ["soft", "dither"])]
    pub keep_lightness: bool,

    /// Recursively include subdirectories
    #[arg(short, long)]
    pub recursive: bool,

    /// How many threads to use, also the most images processed at once [default: number of CPU cores]
    // Without allow_negative_numbers -3 is taken for an unknown flag and the error doesn't mention --jobs
    #[arg(short, long, value_name = "n", value_parser = parse_jobs, allow_negative_numbers = true)]
    pub jobs: Option<NonZeroUsize>,
}

// Built from the palette list, so --help and the errors always name every palette
fn palette_parser() -> impl TypedValueParser<Value = &'static Palette> {
    let values = Palette::all()
        .iter()
        .map(|p| PossibleValue::new(p.name.as_str()).help(p.description.as_str()));
    PossibleValuesParser::new(values)
        .map(|name| Palette::find(&name).expect("only listed names are accepted"))
}

fn parse_strength(s: &str) -> Result<f32, String> {
    let v: f32 = s.parse().map_err(|e| format!("{e}"))?;
    if (0.0..=1.0).contains(&v) {
        Ok(v)
    } else {
        Err("must be between 0 and 1".into())
    }
}

fn parse_softness(s: &str) -> Result<f32, String> {
    let v: f32 = s.parse().map_err(|e| format!("{e}"))?;
    if v > 0.0 && v.is_finite() {
        Ok(v)
    } else {
        Err("must be greater than 0".into())
    }
}

// The default parser only says "invalid digit" for a minus sign
fn parse_jobs(s: &str) -> Result<NonZeroUsize, String> {
    s.parse()
        .map_err(|_| "must be a whole number greater than 0".into())
}

impl Args {
    pub fn jobs(&self) -> usize {
        self.jobs
            .or_else(|| std::thread::available_parallelism().ok())
            .map_or(1, NonZeroUsize::get)
    }

    pub fn method(&self) -> Method {
        if self.soft && self.dither {
            Method::Soft {
                softness: self.softness,
                mix: Mix {
                    strength: self.strength,
                    keep_lightness: self.keep_lightness,
                },
            }
        } else {
            Method::Quantize {
                dither: self.dither,
            }
        }
    }

    // The input comes as a parameter because it can be a file from an input directory, not --input itself
    pub fn output_path(&self, input: &Path) -> PathBuf {
        self.place(input, suffixed_name(input, None).as_ref())
    }

    // Name for --all to build on, without _rosepine so the variant names don't get it twice
    pub fn base_path(&self, input: &Path) -> PathBuf {
        self.place(input, input.file_name().unwrap_or_default())
    }

    // An --output file wins over `name`, which is only used in the --output directory or next to the input
    fn place(&self, input: &Path, name: &OsStr) -> PathBuf {
        match (self.output_dir(), &self.output) {
            (Some(dir), _) => dir.join(name),
            (None, Some(file)) => file.clone(),
            (None, None) => input.with_file_name(name),
        }
    }

    // Where the image will be written, or for --all the name the variant names are built from
    pub fn target(&self, input: &Path) -> PathBuf {
        if self.all {
            self.base_path(input)
        } else {
            self.output_path(input)
        }
    }

    // --output is always a directory with several inputs or an input directory, since they can't all be written to one file
    // A directory counts even when it holds a single image so the meaning of -o doesn't depend on its contents
    // For a single file it is a directory when it looks like one
    // A trailing slash counts so a missing directory is reported as such instead of being written as a file
    pub fn output_dir(&self) -> Option<&Path> {
        let o = self.output.as_deref()?;
        let looks_like_dir = o.is_dir() || o.to_string_lossy().ends_with(['/', MAIN_SEPARATOR]);
        let many = self.input.len() > 1 || self.input.iter().any(|p| p.is_dir());
        (many || looks_like_dir).then_some(o)
    }
}

#[cfg(test)]
mod tests;
