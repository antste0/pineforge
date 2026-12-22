use std::collections::HashSet;

use super::*;

#[test]
fn colors_start_with_base() {
    let base = |name| builtin(name).colors[0];
    assert_eq!(base("r"), [0x19, 0x17, 0x24]);
    assert_eq!(base("m"), [0x23, 0x21, 0x36]);
    assert_eq!(base("d"), [0xfa, 0xf4, 0xed]);
}

// Duplicates would mean a typo in one of the hex tables
#[test]
fn colors_are_unique() {
    for p in Palette::all() {
        assert!(!p.colors.is_empty(), "{} has no colors", p.name);
        for (i, a) in p.colors.iter().enumerate() {
            assert!(
                !p.colors[i + 1..].contains(a),
                "{} has duplicate {a:?}",
                p.name
            );
        }
    }
}

// A repeated name would hide a palette from --palette, a repeated suffix would make --all overwrite its own output
#[test]
fn names_and_suffixes_are_unique() {
    let all = Palette::all();
    let names: HashSet<_> = all.iter().map(|p| &p.name).collect();
    let suffixes: HashSet<_> = all.iter().map(|p| &p.suffix).collect();
    assert_eq!(names.len(), all.len());
    assert_eq!(suffixes.len(), all.len());
}

#[test]
fn palette_can_have_any_number_of_colors() {
    for hexes in [&[0x102030][..], &[0x808080; 40]] {
        let p = Palette::new("x", "", "x", hexes);
        assert_eq!(p.entries().len(), hexes.len());
    }
}
