use std::sync::LazyLock;

use crate::color::rgb_to_oklab;

// A palette color as it gets written out, paired with its Oklab form used for comparisons
pub type PaletteEntry = ([u8; 3], [f32; 3]);

// Rose Pine variants as 0xRRGGBB, in the order of the official palette:
// base, surface, overlay, muted, subtle, text, love, gold, rose, pine, foam, iris, highlight low, highlight med, highlight high
const ROSE_PINE: [u32; 15] = [
    0x191724, 0x1f1d2e, 0x26233a, 0x6e6a86, 0x908caa, 0xe0def4, 0xeb6f92, 0xf6c177, 0xebbcba,
    0x31748f, 0x9ccfd8, 0xc4a7e7, 0x21202e, 0x403d52, 0x524f67,
];
const MOON: [u32; 15] = [
    0x232136, 0x2a273f, 0x393552, 0x6e6a86, 0x908caa, 0xe0def4, 0xeb6f92, 0xf6c177, 0xea9a97,
    0x3e8fb0, 0x9ccfd8, 0xc4a7e7, 0x2a283e, 0x44415a, 0x56526e,
];
const DAWN: [u32; 15] = [
    0xfaf4ed, 0xfffaf3, 0xf2e9e1, 0x9893a5, 0x797593, 0x464261, 0xb4637a, 0xea9d34, 0xd7827e,
    0x286983, 0x56949f, 0x907aa9, 0xf4ede8, 0xdfdad9, 0xcecacd,
];

// Owns its data and has any number of colors, so a palette doesn't have to be known at compile time
#[derive(Debug)]
pub struct Palette {
    // Value of --palette
    pub name: String,
    // Shown in --help
    pub description: String,
    // Tells the --all outputs apart, so it has to be unique
    pub suffix: String,
    // Must not be empty, there would be nothing to map to
    pub colors: Vec<[u8; 3]>,
}

// Everything that lists palettes (--palette, --all, skipping earlier outputs) reads this, so a new one only has to be added here
static PALETTES: LazyLock<Vec<Palette>> = LazyLock::new(|| {
    vec![
        Palette::new("r", "Rose Pine (main)", "main", &ROSE_PINE),
        Palette::new("m", "Rose Pine Moon", "moon", &MOON),
        Palette::new("d", "Rose Pine Dawn", "dawn", &DAWN),
    ]
});

impl Palette {
    pub const DEFAULT: &str = "r";

    fn new(name: &str, description: &str, suffix: &str, hexes: &[u32]) -> Self {
        Self {
            name: name.into(),
            description: description.into(),
            suffix: suffix.into(),
            colors: hexes.iter().copied().map(hex_to_rgb).collect(),
        }
    }

    pub fn all() -> &'static [Palette] {
        &PALETTES
    }

    pub fn find(name: &str) -> Option<&'static Palette> {
        Self::all().iter().find(|p| p.name == name)
    }

    // Converted once up front instead of on every comparison
    pub fn entries(&self) -> Vec<PaletteEntry> {
        self.colors.iter().map(|&c| (c, rgb_to_oklab(c))).collect()
    }
}

const fn hex_to_rgb(hex: u32) -> [u8; 3] {
    // 0xRRGGBB
    // shift each byte down to the lowest position and mask off the rest
    let r: u8 = ((hex >> 16) & 0xFF) as u8;
    let g: u8 = ((hex >> 8) & 0xFF) as u8;
    let b: u8 = (hex & 0xFF) as u8;

    [r, g, b]
}

// Shared by the tests of every module, a missing palette should fail them right away
#[cfg(test)]
pub fn builtin(name: &str) -> &'static Palette {
    Palette::find(name).unwrap()
}

#[cfg(test)]
mod tests;
