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
    // This gray maps to a color only Moon has, while tinting would give a different one
    // So the output only matches when both --no-dither and -p m were applied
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
    let second = dir.join("second.png");
    gradient(false).save(&second).unwrap();
    let missing = dir.join("nope/");
    // several inputs make --output a directory even without the trailing slash
    let bare = dir.join("nope");

    // a single file with and without --all, an input directory, and several files
    for (inputs, output, extra) in [
        (vec![input.as_os_str()], &missing, None),
        (vec![input.as_os_str()], &missing, Some("--all")),
        (vec![dir.as_os_str()], &missing, None),
        (vec![input.as_os_str(), second.as_os_str()], &bare, None),
    ] {
        let mut args = vec!["-i".as_ref()];
        args.extend(inputs);
        args.extend(["-o".as_ref(), output.as_os_str()]);
        args.extend(extra.map(std::ffi::OsStr::new));
        let out = Command::new(env!("CARGO_BIN_EXE_pineforge"))
            .args(&args)
            .output()
            .unwrap();
        assert!(!out.status.success(), "{args:?}");
        assert!(String::from_utf8_lossy(&out.stderr).contains("does not exist"));
    }
    // checking the directory alone isn't enough, a file named nope would mean the output went there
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
fn directory_processes_every_image_in_it() {
    let dir = temp_dir("dir");
    gradient(false).save(dir.join("a.png")).unwrap();
    image::DynamicImage::ImageRgba8(gradient(false))
        .to_rgb8()
        .save(dir.join("b.jpg"))
        .unwrap();
    std::fs::write(dir.join("notes.txt"), "not an image").unwrap();
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    gradient(false).save(dir.join("sub/c.png")).unwrap();

    run(&["-i".as_ref(), dir.as_os_str()]);

    for name in ["a_rosepine.png", "b_rosepine.jpg"] {
        let out = image::open(dir.join(name)).unwrap();
        assert_eq!((out.width(), out.height()), (20, 10), "{name}");
    }
    // subdirectories are not entered
    assert!(!dir.join("sub/c_rosepine.png").exists());
}

#[test]
fn broken_file_does_not_stop_the_rest() {
    let dir = temp_dir("broken");
    gradient(false).save(dir.join("a.png")).unwrap();
    gradient(false).save(dir.join("c.png")).unwrap();
    std::fs::write(dir.join("b.png"), "not an image").unwrap();

    // one thread and files named in order, so c.png only starts after b.png has already failed
    let out = Command::new(env!("CARGO_BIN_EXE_pineforge"))
        .args(["-j", "1", "-i"])
        .args(["a.png", "b.png", "c.png"].map(|name| dir.join(name)))
        .output()
        .unwrap();

    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("b.png"), "{stderr}");
    assert!(stderr.contains("1 of 3 files failed"), "{stderr}");
    assert!(dir.join("a_rosepine.png").exists());
    assert!(dir.join("c_rosepine.png").exists());
    assert!(!dir.join("b_rosepine.png").exists());
}

#[test]
fn directory_matches_single_file_runs() {
    let dir = temp_dir("dir_matches_single");
    let input = dir.join("in");
    std::fs::create_dir_all(&input).unwrap();
    gradient(true).save(input.join("a.png")).unwrap();

    run(&["-i".as_ref(), input.as_os_str()]);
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
fn directory_with_output_directory() {
    let dir = temp_dir("dir_output_dir");
    let input = dir.join("in");
    let out = dir.join("out");
    std::fs::create_dir_all(&input).unwrap();
    std::fs::create_dir_all(&out).unwrap();
    gradient(false).save(input.join("a.png")).unwrap();
    gradient(false).save(input.join("b.png")).unwrap();

    // no trailing slash, with an input directory --output is a directory anyway
    run(&[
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
fn directory_with_all() {
    let dir = temp_dir("dir_all");
    gradient(false).save(dir.join("a.png")).unwrap();
    gradient(false).save(dir.join("b.png")).unwrap();

    run(&["-i".as_ref(), dir.as_os_str(), "--all".as_ref()]);

    for stem in ["a", "b"] {
        for suffix in ["main", "moon", "dawn"] {
            let name = format!("{stem}_rosepine_{suffix}.png");
            assert!(dir.join(&name).exists(), "missing {name}");
        }
    }
}

#[test]
fn several_inputs() {
    let dir = temp_dir("several_inputs");
    gradient(false).save(dir.join("a.png")).unwrap();
    gradient(true).save(dir.join("b.png")).unwrap();
    let out = dir.join("out");
    std::fs::create_dir_all(&out).unwrap();

    let (a, b) = (dir.join("a.png"), dir.join("b.png"));
    run(&["-i".as_ref(), a.as_os_str(), b.as_os_str()]);
    // no trailing slash, with several inputs --output is a directory anyway
    run(&[
        "-i".as_ref(),
        a.as_os_str(),
        b.as_os_str(),
        "-o".as_ref(),
        out.as_os_str(),
    ]);

    for name in ["a_rosepine.png", "b_rosepine.png"] {
        assert!(dir.join(name).exists(), "missing {name}");
        assert!(out.join(name).exists(), "missing out/{name}");
    }
}

#[test]
fn several_inputs_with_same_name_fail() {
    let dir = temp_dir("several_inputs_collision");
    let out = dir.join("out");
    for sub in ["x", "y", "out"] {
        std::fs::create_dir_all(dir.join(sub)).unwrap();
    }
    let (x, y) = (dir.join("x/a.png"), dir.join("y/a.png"));
    gradient(false).save(&x).unwrap();
    gradient(false).save(&y).unwrap();

    // which inputs collide is covered by the collect tests, this one checks the whole run
    let run_out = Command::new(env!("CARGO_BIN_EXE_pineforge"))
        .args([
            "-i".as_ref(),
            x.as_os_str(),
            y.as_os_str(),
            "-o".as_ref(),
            out.as_os_str(),
        ])
        .output()
        .unwrap();
    assert!(!run_out.status.success());
    assert!(String::from_utf8_lossy(&run_out.stderr).contains("would both be written to"));
    // nothing is written, not even the first file
    assert!(!out.join("a_rosepine.png").exists());
}

#[test]
fn directory_without_images_is_reported() {
    let dir = temp_dir("dir_no_images");
    let empty = dir.join("empty");
    let done = dir.join("done");
    std::fs::create_dir_all(&empty).unwrap();
    std::fs::create_dir_all(&done).unwrap();
    std::fs::write(empty.join("notes.txt"), "not an image").unwrap();
    // like empty, done has nothing to transform, it only holds outputs of an earlier run
    gradient(false).save(done.join("a_rosepine.png")).unwrap();
    gradient(false).save(dir.join("b.png")).unwrap();

    // the other inputs still get transformed, a directory without images is not an error
    let out = run(&[
        "-i".as_ref(),
        empty.as_os_str(),
        done.as_os_str(),
        dir.join("b.png").as_os_str(),
    ]);

    let stderr = String::from_utf8_lossy(&out.stderr);
    for d in [&empty, &done] {
        let line = format!("no images to transform in {}", d.display());
        assert!(stderr.contains(&line), "missing `{line}`:\n{stderr}");
    }
    assert!(dir.join("b_rosepine.png").exists());
}

#[test]
fn directory_skips_already_processed_files() {
    // --all names its outputs differently, so both naming schemes are checked
    for (name, extra) in [("dir_rerun", None), ("dir_rerun_all", Some("--all"))] {
        let dir = temp_dir(name);
        gradient(false).save(dir.join("a.png")).unwrap();
        let mut args = vec!["-i".as_ref(), dir.as_os_str()];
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

#[test]
fn shell_glob_expands_to_several_inputs() {
    let dir = temp_dir("shell_glob");
    let out = dir.join("out");
    std::fs::create_dir_all(&out).unwrap();
    gradient(false).save(dir.join("a.png")).unwrap();
    gradient(true).save(dir.join("b.png")).unwrap();
    image::DynamicImage::ImageRgba8(gradient(false))
        .to_rgb8()
        .save(dir.join("c.jpg"))
        .unwrap();

    // pineforge never sees the pattern, the shell turns it into one argument per file
    // The binary goes in as $0 so its path needs no quoting inside the script
    let sh = |script: &str| {
        Command::new("sh")
            .args(["-c", script, env!("CARGO_BIN_EXE_pineforge")])
            .current_dir(&dir)
            .output()
            .unwrap()
    };

    let res = sh(r#""$0" -i *.png -o out"#);
    assert!(
        res.status.success(),
        "{}",
        String::from_utf8_lossy(&res.stderr)
    );
    for name in ["a_rosepine.png", "b_rosepine.png"] {
        assert!(out.join(name).exists(), "missing out/{name}");
    }
    assert!(!out.join("c_rosepine.jpg").exists());

    // sh passes a pattern without matches through as is, which must fail like any missing file
    let res = sh(r#""$0" -i *.webp"#);
    assert!(!res.status.success());
    let stderr = String::from_utf8_lossy(&res.stderr);
    assert!(stderr.contains("*.webp"), "{stderr}");
}

#[test]
fn shell_glob_rerun_skips_earlier_outputs() {
    let dir = temp_dir("shell_glob_rerun");
    gradient(false).save(dir.join("a.png")).unwrap();
    let sh = |script: &str| {
        Command::new("sh")
            .args(["-c", script, env!("CARGO_BIN_EXE_pineforge")])
            .current_dir(&dir)
            .output()
            .unwrap()
    };

    // the second run's glob also matches a_rosepine.png written by the first one
    for _ in 0..2 {
        let res = sh(r#""$0" -i *.png"#);
        assert!(
            res.status.success(),
            "{}",
            String::from_utf8_lossy(&res.stderr)
        );
    }
    assert!(dir.join("a_rosepine.png").exists());
    assert!(!dir.join("a_rosepine_rosepine.png").exists());

    // with nothing left to transform the run fails instead of succeeding without output
    let res = sh(r#""$0" -i a_rosepine.png"#);
    assert!(!res.status.success());
    let stderr = String::from_utf8_lossy(&res.stderr);
    assert!(stderr.contains("nothing to transform"), "{stderr}");
    assert!(!dir.join("a_rosepine_rosepine.png").exists());
}
