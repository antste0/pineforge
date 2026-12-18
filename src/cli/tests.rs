use clap::error::ErrorKind;

use super::*;
use crate::filter::Mix;
use crate::process::Method;

fn try_parse(args: &[&str]) -> Result<Args, clap::Error> {
    Args::try_parse_from(std::iter::once("pineforge").chain(args.iter().copied()))
}

fn parse(args: &[&str]) -> Args {
    try_parse(args).unwrap()
}

// Returns the kind, so a test can't pass because of an unrelated error like a misspelled flag
fn error_kind(args: &[&str]) -> ErrorKind {
    try_parse(args).unwrap_err().kind()
}

#[test]
fn output_path_next_to_input() {
    let args = parse(&["-i", "dir/sub/photo.jpg"]);
    assert_eq!(
        args.output_path(&args.input[0]),
        PathBuf::from("dir/sub/photo_rosepine.jpg")
    );
}

#[test]
fn output_path_without_extension_falls_back_to_png() {
    let args = parse(&["-i", "photo"]);
    assert_eq!(
        args.output_path(&args.input[0]),
        PathBuf::from("photo_rosepine.png")
    );
}

// Any directory that exists will do, the tests only need -i to point at one
const DIR: &str = env!("CARGO_MANIFEST_DIR");

#[test]
fn input_directory_output_is_a_directory() {
    let args = parse(&["-i", DIR, "-o", "out"]);
    let file = Path::new(DIR).join("photo.jpg");
    assert_eq!(args.output_dir(), Some(Path::new("out")));
    assert_eq!(
        args.output_path(&file),
        PathBuf::from("out/photo_rosepine.jpg")
    );
    // --all adds _rosepine_<variant> itself, so the base keeps the plain name
    assert_eq!(args.base_path(&file), PathBuf::from("out/photo.jpg"));
}

#[test]
fn input_directory_without_output_writes_next_to_files() {
    let args = parse(&["-i", DIR]);
    let file = Path::new(DIR).join("photo.jpg");
    assert_eq!(
        args.output_path(&file),
        Path::new(DIR).join("photo_rosepine.jpg")
    );
    assert_eq!(args.base_path(&file), file);
}

#[test]
fn all_output_can_be_file_or_directory() {
    let file = Path::new("in/photo.jpg");
    let args = parse(&["-i", "in/photo.jpg", "--all", "-o", "out/name.png"]);
    assert_eq!(args.base_path(file), PathBuf::from("out/name.png"));
    assert_eq!(args.output_dir(), None);

    // a directory that doesn't exist yet is recognised by the trailing slash
    let args = parse(&["-i", "in/photo.jpg", "--all", "-o", "out/"]);
    assert_eq!(args.base_path(file), PathBuf::from("out/photo.jpg"));
    assert_eq!(args.output_dir(), Some(Path::new("out/")));
}

#[test]
fn single_output_can_be_file_or_directory() {
    let file = Path::new("in/photo.jpg");
    let args = parse(&["-i", "in/photo.jpg", "-o", "out/name.png"]);
    assert_eq!(args.output_path(file), PathBuf::from("out/name.png"));

    let args = parse(&["-i", "in/photo.jpg", "-o", "out/"]);
    assert_eq!(
        args.output_path(file),
        PathBuf::from("out/photo_rosepine.jpg")
    );
    assert_eq!(args.output_dir(), Some(Path::new("out/")));
}

#[test]
fn several_inputs() {
    let expected = [PathBuf::from("a.png"), PathBuf::from("b.jpg")];
    // after one -i until the next flag, and with -i repeated
    assert_eq!(parse(&["-i", "a.png", "b.jpg", "--all"]).input, expected);
    assert_eq!(parse(&["-i", "a.png", "-i", "b.jpg"]).input, expected);
    assert_eq!(error_kind(&[]), ErrorKind::MissingRequiredArgument);
}

#[test]
fn several_inputs_output_is_a_directory() {
    // no trailing slash, it still can't be one file for both inputs
    let args = parse(&["-i", "in/a.png", "in/b.png", "-o", "out"]);
    assert_eq!(args.output_dir(), Some(Path::new("out")));
    assert_eq!(
        args.target(Path::new("in/b.png")),
        PathBuf::from("out/b_rosepine.png")
    );
}

#[test]
fn method_defaults_to_soft() {
    assert_eq!(
        parse(&["-i", "p.png"]).method(),
        Method::Soft {
            softness: 0.02,
            mix: Mix {
                strength: 0.7,
                keep_lightness: false
            }
        }
    );
}

#[test]
fn method_variants() {
    assert_eq!(
        parse(&["-i", "p.png", "--softness", "0.05", "--strength", "0.5"]).method(),
        Method::Soft {
            softness: 0.05,
            mix: Mix {
                strength: 0.5,
                keep_lightness: false
            }
        }
    );
    assert_eq!(
        parse(&["-i", "p.png", "--keep-lightness"]).method(),
        Method::Soft {
            softness: 0.02,
            mix: Mix {
                strength: 0.7,
                keep_lightness: true
            }
        }
    );
    assert_eq!(
        parse(&["-i", "p.png", "--no-soft"]).method(),
        Method::Quantize { dither: true }
    );
    assert_eq!(
        parse(&["-i", "p.png", "--no-soft", "--no-dither"]).method(),
        Method::Quantize { dither: false }
    );
    assert_eq!(
        parse(&["-i", "p.png", "--no-dither"]).method(),
        Method::Quantize { dither: false }
    );
}

#[test]
fn filter_flags_reject_bad_combinations() {
    // these only mean something when tinting, and --no-dither turns tinting off too
    for off in ["--no-soft", "--no-dither"] {
        for flag in [
            &["--strength", "0.5"][..],
            &["--keep-lightness"],
            &["--softness", "0.1"],
        ] {
            let args = [&["-i", "p.png", off], flag].concat();
            assert_eq!(error_kind(&args), ErrorKind::ArgumentConflict, "{args:?}");
        }
    }
}

#[test]
fn filter_values_are_validated() {
    // with a space clap would read -0.1 as an unknown flag and never check the range
    for value in [
        "--strength=1.5",
        "--strength=-0.1",
        "--strength=nan",
        "--softness=0",
        "--softness=nan",
        "--softness=inf",
    ] {
        let args = ["-i", "p.png", value];
        assert_eq!(error_kind(&args), ErrorKind::ValueValidation, "{args:?}");
    }
    // both ends of the strength range are valid
    assert!(try_parse(&["-i", "p.png", "--strength", "0"]).is_ok());
    assert!(try_parse(&["-i", "p.png", "--strength", "1"]).is_ok());
}

#[test]
fn jobs_default_to_cpu_cores() {
    let cores = std::thread::available_parallelism().unwrap().get();
    assert_eq!(parse(&["-i", "a.png"]).jobs(), cores);
    assert_eq!(parse(&["-i", "a.png", "-j", "3"]).jobs(), 3);
    // zero threads would never process anything
    assert_eq!(
        error_kind(&["-i", "a.png", "-j", "0"]),
        ErrorKind::ValueValidation
    );
}

#[test]
fn negative_jobs_are_rejected_as_a_jobs_value() {
    // not UnknownArgument, the error has to point at --jobs
    for args in [["-i", "a.png", "-j", "-3"], ["-i", "a.png", "--jobs", "-3"]] {
        let err = try_parse(&args).unwrap_err();
        assert_eq!(err.kind(), ErrorKind::ValueValidation);
        assert!(err.to_string().contains("greater than 0"), "{err}");
    }
}
