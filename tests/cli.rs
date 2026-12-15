use std::path::{Path, PathBuf};
use std::process::Command;

// Each test gets its own directory, so they can run in parallel
fn temp_dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn run(args: &[&std::ffi::OsStr]) -> std::process::Output {
    let out = Command::new(env!("CARGO_BIN_EXE_pineforge"))
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    out
}

fn gradient(alpha: bool) -> image::RgbaImage {
    image::RgbaImage::from_fn(20, 10, |x, y| {
        let a = if alpha { (x * 12) as u8 } else { 255 };
        image::Rgba([(x * 12) as u8, (y * 25) as u8, 90, a])
    })
}

#[test]
fn default_output_name_and_size() {
    let dir = temp_dir("default_output");
    let input = dir.join("in.png");
    gradient(false).save(&input).unwrap();

    run(&["-i".as_ref(), input.as_os_str()]);

    let out = image::open(dir.join("in_rosepine.png")).unwrap();
    assert_eq!((out.width(), out.height()), (20, 10));
}

#[test]
fn png_keeps_alpha() {
    let dir = temp_dir("png_alpha");
    let input = dir.join("in.png");
    let output = dir.join("out.png");
    let img = gradient(true);
    img.save(&input).unwrap();

    run(&[
        "-i".as_ref(),
        input.as_os_str(),
        "-o".as_ref(),
        output.as_os_str(),
    ]);

    let result = image::open(&output).unwrap();
    assert!(result.color().has_alpha());
    let result = result.to_rgba8();
    for (out, orig) in result.pixels().zip(img.pixels()) {
        assert_eq!(out.0[3], orig.0[3]);
    }
}

#[test]
fn opaque_input_drops_alpha() {
    let dir = temp_dir("opaque");
    let input = dir.join("in.jpg");
    let output = dir.join("out.png");
    image::DynamicImage::ImageRgba8(gradient(false))
        .to_rgb8()
        .save(&input)
        .unwrap();

    run(&[
        "-i".as_ref(),
        input.as_os_str(),
        "-o".as_ref(),
        output.as_os_str(),
    ]);

    assert!(!image::open(&output).unwrap().color().has_alpha());
}

#[test]
fn jpeg_output_from_transparent_input() {
    let dir = temp_dir("jpeg_out");
    let input = dir.join("in.png");
    let output = dir.join("out.jpg");
    gradient(true).save(&input).unwrap();

    run(&[
        "-i".as_ref(),
        input.as_os_str(),
        "-o".as_ref(),
        output.as_os_str(),
    ]);

    assert!(!image::open(&output).unwrap().color().has_alpha());
}

#[test]
fn no_dither_maps_to_single_color() {
    let dir = temp_dir("no_dither");
    let input = dir.join("in.png");
    let output = dir.join("out.png");
    // This gray lands on a color only Moon has, and tinting it gives something else, so a dropped flag shows up
    image::RgbaImage::from_pixel(8, 8, image::Rgba([40, 40, 40, 255]))
        .save(&input)
        .unwrap();

    run(&[
        "-i".as_ref(),
        input.as_os_str(),
        "-o".as_ref(),
        output.as_os_str(),
        "--no-dither".as_ref(),
        "-p".as_ref(),
        "m".as_ref(),
    ]);

    // Moon's highlight low
    let out = image::open(&output).unwrap().to_rgb8();
    assert!(out.pixels().all(|p| p.0 == [0x2a, 0x28, 0x3e]));
}

#[test]
fn missing_input_fails() {
    let dir = temp_dir("missing");
    let status = Command::new(env!("CARGO_BIN_EXE_pineforge"))
        .args(["-i".as_ref(), dir.join("nope.png").as_os_str()])
        .output()
        .unwrap()
        .status;
    assert!(!status.success());
}

#[test]
fn all_writes_every_palette_variant() {
    let dir = temp_dir("all_variants");
    let input = dir.join("in.png");
    gradient(false).save(&input).unwrap();

    run(&["-i".as_ref(), input.as_os_str(), "--all".as_ref()]);

    // each variant must be identical to running that palette on its own
    for (suffix, palette) in [("main", "r"), ("moon", "m"), ("dawn", "d")] {
        let single = dir.join(format!("single_{suffix}.png"));
        run(&[
            "-i".as_ref(),
            input.as_os_str(),
            "-o".as_ref(),
            single.as_os_str(),
            "-p".as_ref(),
            palette.as_ref(),
        ]);

        let all = image::open(dir.join(format!("in_rosepine_{suffix}.png")))
            .unwrap()
            .to_rgb8();
        assert_eq!(
            all,
            image::open(&single).unwrap().to_rgb8(),
            "{suffix} differs from -p {palette}"
        );
    }
}

#[test]
fn all_with_output_uses_output_name() {
    let dir = temp_dir("all_with_output");
    let input = dir.join("in.png");
    let output = dir.join("out.png");
    gradient(false).save(&input).unwrap();

    run(&[
        "-i".as_ref(),
        input.as_os_str(),
        "-o".as_ref(),
        output.as_os_str(),
        "--all".as_ref(),
    ]);

    for suffix in ["main", "moon", "dawn"] {
        assert!(
            dir.join(format!("out_rosepine_{suffix}.png")).exists(),
            "missing out_rosepine_{suffix}.png"
        );
    }
    assert!(!output.exists());
}

#[test]
fn all_with_output_directory() {
    let dir = temp_dir("all_with_output_dir");
    let input = dir.join("in.png");
    let out = dir.join("out");
    std::fs::create_dir_all(&out).unwrap();
    gradient(false).save(&input).unwrap();

    run(&[
        "-i".as_ref(),
        input.as_os_str(),
        "-o".as_ref(),
        out.as_os_str(),
        "--all".as_ref(),
    ]);

    for suffix in ["main", "moon", "dawn"] {
        assert!(
            out.join(format!("in_rosepine_{suffix}.png")).exists(),
            "missing out/in_rosepine_{suffix}.png"
        );
    }
}

#[test]
fn output_directory() {
    let dir = temp_dir("output_dir");
    let input = dir.join("in.png");
    let out = dir.join("out");
    std::fs::create_dir_all(&out).unwrap();
    gradient(false).save(&input).unwrap();

    run(&[
        "-i".as_ref(),
        input.as_os_str(),
        "-o".as_ref(),
        out.as_os_str(),
    ]);

    assert!(out.join("in_rosepine.png").exists());
}

#[test]
fn missing_output_directory_fails() {
    let dir = temp_dir("missing_output_dir");
    let input = dir.join("in.png");
    gradient(false).save(&input).unwrap();
    let missing = dir.join("nope/");

    // bulk takes the directory as input, the other modes the single file
    for (input_arg, extra) in [
        (input.as_os_str(), None),
        (input.as_os_str(), Some("--all")),
        (dir.as_os_str(), Some("-b")),
    ] {
        let mut args = vec!["-i".as_ref(), input_arg, "-o".as_ref(), missing.as_os_str()];
        args.extend(extra.map(std::ffi::OsStr::new));
        let out = Command::new(env!("CARGO_BIN_EXE_pineforge"))
            .args(&args)
            .output()
            .unwrap();
        assert!(!out.status.success(), "{args:?}");
        assert!(String::from_utf8_lossy(&out.stderr).contains("does not exist"));
    }
    assert!(!dir.join("nope").exists());
}

#[test]
fn all_with_palette_fails() {
    let dir = temp_dir("all_with_palette");
    let input = dir.join("in.png");
    gradient(false).save(&input).unwrap();

    let out = Command::new(env!("CARGO_BIN_EXE_pineforge"))
        .args([
            "-i".as_ref(),
            input.as_os_str(),
            "--all".as_ref(),
            "-p".as_ref(),
            "m".as_ref(),
        ])
        .output()
        .unwrap();

    // the input is valid, so the only reason to fail is the conflicting flags
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("cannot be used with"));
    assert!(!dir.join("in_rosepine_moon.png").exists());
}

#[test]
fn no_soft_limits_the_output_to_the_palette() {
    let dir = temp_dir("no_soft");
    let input = dir.join("in.png");
    let output = dir.join("out.png");
    gradient(false).save(&input).unwrap();

    run(&[
        "-i".as_ref(),
        input.as_os_str(),
        "-o".as_ref(),
        output.as_os_str(),
        "--no-soft".as_ref(),
    ]);

    let mut colors: Vec<_> = image::open(&output)
        .unwrap()
        .to_rgb8()
        .pixels()
        .map(|p| p.0)
        .collect();
    colors.sort();
    colors.dedup();
    // every palette has 15 colors
    assert!(colors.len() <= 15, "{} colors", colors.len());
}

#[test]
fn bulk_processes_every_image_in_directory() {
    let dir = temp_dir("bulk");
    gradient(false).save(dir.join("a.png")).unwrap();
    image::DynamicImage::ImageRgba8(gradient(false))
        .to_rgb8()
        .save(dir.join("b.jpg"))
        .unwrap();
    std::fs::write(dir.join("notes.txt"), "not an image").unwrap();
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    gradient(false).save(dir.join("sub/c.png")).unwrap();

    run(&["-b".as_ref(), "-i".as_ref(), dir.as_os_str()]);

    for name in ["a_rosepine.png", "b_rosepine.jpg"] {
        let out = image::open(dir.join(name)).unwrap();
        assert_eq!((out.width(), out.height()), (20, 10), "{name}");
    }
    // bulk does not recurse
    assert!(!dir.join("sub/c_rosepine.png").exists());
}

#[test]
fn bulk_matches_single_file_runs() {
    let dir = temp_dir("bulk_matches_single");
    let input = dir.join("in");
    std::fs::create_dir_all(&input).unwrap();
    gradient(true).save(input.join("a.png")).unwrap();

    run(&["-b".as_ref(), "-i".as_ref(), input.as_os_str()]);
    let single = dir.join("single.png");
    run(&[
        "-i".as_ref(),
        input.join("a.png").as_os_str(),
        "-o".as_ref(),
        single.as_os_str(),
    ]);

    assert_eq!(
        image::open(input.join("a_rosepine.png"))
            .unwrap()
            .to_rgba8(),
        image::open(&single).unwrap().to_rgba8()
    );
}

#[test]
fn bulk_with_output_directory() {
    let dir = temp_dir("bulk_output_dir");
    let input = dir.join("in");
    let out = dir.join("out");
    std::fs::create_dir_all(&input).unwrap();
    std::fs::create_dir_all(&out).unwrap();
    gradient(false).save(input.join("a.png")).unwrap();
    gradient(false).save(input.join("b.png")).unwrap();

    // no trailing slash, with --bulk --output is a directory anyway
    run(&[
        "-b".as_ref(),
        "-i".as_ref(),
        input.as_os_str(),
        "-o".as_ref(),
        out.as_os_str(),
    ]);

    for name in ["a_rosepine.png", "b_rosepine.png"] {
        assert!(out.join(name).exists(), "missing out/{name}");
        assert!(!input.join(name).exists(), "{name} written next to input");
    }
}

#[test]
fn bulk_with_all() {
    let dir = temp_dir("bulk_all");
    gradient(false).save(dir.join("a.png")).unwrap();
    gradient(false).save(dir.join("b.png")).unwrap();

    run(&[
        "-b".as_ref(),
        "-i".as_ref(),
        dir.as_os_str(),
        "--all".as_ref(),
    ]);

    for stem in ["a", "b"] {
        for suffix in ["main", "moon", "dawn"] {
            let name = format!("{stem}_rosepine_{suffix}.png");
            assert!(dir.join(&name).exists(), "missing {name}");
        }
    }
}

#[test]
fn bulk_missing_input_directory_fails() {
    let dir = temp_dir("bulk_missing_input");
    let out = Command::new(env!("CARGO_BIN_EXE_pineforge"))
        .args(["-b".as_ref(), "-i".as_ref(), dir.join("nope").as_os_str()])
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("failed to read"));
}

#[test]
fn bulk_skips_already_processed_files() {
    // --all names its outputs differently, so both naming schemes are checked
    for (name, extra) in [("bulk_rerun", None), ("bulk_rerun_all", Some("--all"))] {
        let dir = temp_dir(name);
        gradient(false).save(dir.join("a.png")).unwrap();
        let mut args = vec!["-b".as_ref(), "-i".as_ref(), dir.as_os_str()];
        args.extend(extra.map(std::ffi::OsStr::new));
        let listing = || {
            let mut names: Vec<_> = std::fs::read_dir(&dir)
                .unwrap()
                .map(|e| e.unwrap().file_name())
                .collect();
            names.sort();
            names
        };

        run(&args);
        let first = listing();
        // a second run must not treat the outputs of the first one as new inputs
        let out = String::from_utf8_lossy(&run(&args).stdout).into_owned();
        assert_eq!(listing(), first, "{args:?}");
        // every output of the first run is reported, the original is not
        for name in first.iter().filter(|n| *n != "a.png") {
            let line = format!("Skipping {}", dir.join(name).display());
            assert!(out.contains(&line), "missing `{line}`:\n{out}");
        }
        assert_eq!(out.matches("Skipping").count(), first.len() - 1, "{out}");
    }
}
