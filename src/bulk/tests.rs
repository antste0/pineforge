use std::fs;

use super::*;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("pineforge_bulk_{name}"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn names(files: &[PathBuf]) -> Vec<String> {
    files
        .iter()
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect()
}

#[test]
fn keeps_only_readable_images() {
    let dir = temp_dir("readable");
    // the name only counts as processed with the exact suffix
    let images = [
        "a.png",
        "b.jpg",
        "c.jpeg",
        "d.webp",
        "e.JPG",
        "rosepine.png",
        "x_rosepine_other.png",
    ];
    let others = [
        "f.gif",
        "g.txt",
        "noext",
        "h_rosepine.png",
        "i_rosepine_main.jpg",
        "j_rosepine_moon.webp",
        "k_rosepine_dawn.png",
    ];
    // only the extension decides, so empty files are enough
    for name in images.iter().chain(&others) {
        fs::write(dir.join(name), b"").unwrap();
    }

    let files = get_files(&dir, false).unwrap();
    let found = names(&files);
    // names in a directory are unique, so equal counts plus every image found means the sets are equal
    assert_eq!(found.len(), images.len(), "{found:?}");
    assert!(
        images.iter().all(|i| found.iter().any(|f| f == i)),
        "{found:?}"
    );
    assert!(files.iter().all(|p| p.parent() == Some(dir.as_path())));
}

#[test]
fn skips_subdirectories() {
    let dir = temp_dir("subdirs");
    // a directory with an image extension must not end up in the list
    fs::create_dir_all(dir.join("folder.png")).unwrap();
    fs::create_dir_all(dir.join("sub")).unwrap();
    fs::write(dir.join("sub/inner.png"), b"").unwrap();
    fs::write(dir.join("top.png"), b"").unwrap();

    assert_eq!(names(&get_files(&dir, false).unwrap()), ["top.png"]);
}

#[test]
fn collect_recursive_searches_subdirectories() {
    let dir = temp_dir("recursive");
    fs::create_dir_all(dir.join("sub/deeper")).unwrap();
    fs::write(dir.join("top.png"), b"").unwrap();
    fs::write(dir.join("sub/inner.png"), b"").unwrap();
    fs::write(dir.join("sub/deeper/deep.jpg"), b"").unwrap();
    // earlier outputs are skipped at every level, not only the top one
    fs::write(dir.join("sub/inner_rosepine.png"), b"").unwrap();
    // a link back to the top would never end if links were followed
    #[cfg(unix)]
    std::os::unix::fs::symlink(&dir, dir.join("sub/loop")).unwrap();

    let mut found = collect(&args(&["-i".as_ref(), dir.as_os_str(), "-r".as_ref()])).unwrap();
    // directory order isn't fixed, so compare sorted
    found.sort();
    assert_eq!(
        found,
        [
            dir.join("sub/deeper/deep.jpg"),
            dir.join("sub/inner.png"),
            dir.join("top.png"),
        ]
    );
}

#[test]
fn empty_directory_gives_no_files() {
    assert!(get_files(&temp_dir("empty"), false).unwrap().is_empty());
}

#[test]
fn missing_directory_is_an_error() {
    let dir = temp_dir("missing").join("nope");
    assert!(get_files(&dir, false).is_err());
}

#[test]
fn recognises_every_output_name() {
    // built from the same function as the real outputs, so a new palette or naming change is covered without editing this test
    for variant in std::iter::once(None).chain(Palette::all().iter().map(Some)) {
        let name = format!("photo{}.png", output_suffix(variant));
        assert!(processed(Path::new(&name)), "{name}");
    }
    assert!(!processed(Path::new("photo.png")));
}

fn args(list: &[&std::ffi::OsStr]) -> Args {
    use clap::Parser;
    Args::try_parse_from(std::iter::once("pineforge".as_ref()).chain(list.iter().copied())).unwrap()
}

#[test]
fn collect_expands_directories_and_keeps_files() {
    let dir = temp_dir("collect_mixed");
    fs::create_dir_all(dir.join("d")).unwrap();
    fs::write(dir.join("d/a.png"), b"").unwrap();
    let file = dir.join("b.png");
    fs::write(&file, b"").unwrap();
    // a file given directly is skipped like in a directory when it looks like an earlier output
    let output = dir.join("b_rosepine.png");
    fs::write(&output, b"").unwrap();

    let files = collect(&args(&[
        "-i".as_ref(),
        dir.join("d").as_os_str(),
        file.as_os_str(),
        output.as_os_str(),
    ]))
    .unwrap();
    assert_eq!(files, [dir.join("d/a.png"), file]);
}

#[test]
fn collect_fails_when_only_outputs_are_given() {
    let dir = temp_dir("collect_only_outputs");
    let output = dir.join("a_rosepine.png");
    fs::write(&output, b"").unwrap();

    let err = collect(&args(&["-i".as_ref(), output.as_os_str()])).unwrap_err();
    assert!(err.contains("nothing to transform"), "{err}");
}

#[test]
fn collect_reports_same_target() {
    let dir = temp_dir("collect_collision");
    for sub in ["x", "y"] {
        fs::create_dir_all(dir.join(sub)).unwrap();
        fs::write(dir.join(sub).join("a.png"), b"").unwrap();
    }
    let (x, y) = (dir.join("x"), dir.join("y"));

    // next to their inputs the names don't meet
    assert!(collect(&args(&["-i".as_ref(), x.as_os_str(), y.as_os_str()])).is_ok());

    // in one --output directory they do, also with --all where the base names collide
    for extra in [None, Some("--all")] {
        let mut list = vec![
            "-i".as_ref(),
            x.as_os_str(),
            y.as_os_str(),
            "-o".as_ref(),
            "out".as_ref(),
        ];
        list.extend(extra.map(std::ffi::OsStr::new));
        let err = collect(&args(&list)).unwrap_err();
        assert!(err.contains("would both be written to"), "{err}");
    }
}

#[test]
fn collect_keeps_missing_path() {
    // a missing path isn't a directory, so it stays on the list and fails later when opened
    // An output name doesn't change that, there is no earlier run to skip
    let dir = temp_dir("collect_missing");
    let missing = dir.join("nope");
    let missing_output = dir.join("nope_rosepine.png");
    let files = collect(&args(&[
        "-i".as_ref(),
        missing.as_os_str(),
        missing_output.as_os_str(),
    ]))
    .unwrap();
    assert_eq!(files, [missing, missing_output]);
}
