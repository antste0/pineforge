# pineforge
Transform any image to fit the Rose Pine palette, built in Rust

[![Crates.io Version](https://img.shields.io/crates/v/pineforge?style=plastic&logo=rust)](https://crates.io/crates/pineforge)
[![CI](https://img.shields.io/github/actions/workflow/status/antste0/pineforge/ci.yml?branch=main&style=plastic&logo=github&label=CI)](https://github.com/antste0/pineforge/actions/workflows/ci.yml)

## Examples
<table>
  <tr>
    <td align="center" width="25%"><img src="./thumbnails/chicago_skyline/pexels-guillermo-gallegos-2147620696-33749825.jpg" width="100%" alt="Original"><br>Original</td>
    <td align="center" width="25%"><img src="./thumbnails/chicago_skyline/pexels-guillermo-gallegos-2147620696-33749825_rosepine_main.jpg" width="100%" alt="Rose Pine"><br>Rose Pine</td>
    <td align="center" width="25%"><img src="./thumbnails/chicago_skyline/pexels-guillermo-gallegos-2147620696-33749825_rosepine_moon.jpg" width="100%" alt="Rose Pine Moon"><br>Rose Pine Moon</td>
    <td align="center" width="25%"><img src="./thumbnails/chicago_skyline/pexels-guillermo-gallegos-2147620696-33749825_rosepine_dawn.jpg" width="100%" alt="Rose Pine Dawn"><br>Rose Pine Dawn</td>
  </tr>
</table>

[image](https://www.pexels.com/photo/aerial-view-of-chicago-skyline-at-dawn-33749825/) by [Guillermo Gallegos](https://www.instagram.com/M3mo10/)

<details>
<summary>More examples</summary>

<table>
  <tr>
    <td align="center" width="25%"><img src="./thumbnails/hosta_leaves/pexels-natalya-sh-83912098-8975687.jpg" width="100%" alt="Original"><br>Original</td>
    <td align="center" width="25%"><img src="./thumbnails/hosta_leaves/pexels-natalya-sh-83912098-8975687_rosepine_main.jpg" width="100%" alt="Rose Pine"><br>Rose Pine</td>
    <td align="center" width="25%"><img src="./thumbnails/hosta_leaves/pexels-natalya-sh-83912098-8975687_rosepine_moon.jpg" width="100%" alt="Rose Pine Moon"><br>Rose Pine Moon</td>
    <td align="center" width="25%"><img src="./thumbnails/hosta_leaves/pexels-natalya-sh-83912098-8975687_rosepine_dawn.jpg" width="100%" alt="Rose Pine Dawn"><br>Rose Pine Dawn</td>
  </tr>
</table>

[image](https://www.pexels.com/photo/green-leaves-in-close-up-photography-8975687/) by Natalya Sh

<table>
  <tr>
    <td align="center" width="25%"><img src="./thumbnails/ghent_cityscape/pexels-daniqux-30223875.jpg" width="100%" alt="Original"><br>Original</td>
    <td align="center" width="25%"><img src="./thumbnails/ghent_cityscape/pexels-daniqux-30223875_rosepine_main.jpg" width="100%" alt="Rose Pine"><br>Rose Pine</td>
    <td align="center" width="25%"><img src="./thumbnails/ghent_cityscape/pexels-daniqux-30223875_rosepine_moon.jpg" width="100%" alt="Rose Pine Moon"><br>Rose Pine Moon</td>
    <td align="center" width="25%"><img src="./thumbnails/ghent_cityscape/pexels-daniqux-30223875_rosepine_dawn.jpg" width="100%" alt="Rose Pine Dawn"><br>Rose Pine Dawn</td>
  </tr>
</table>

[image](https://www.pexels.com/photo/historic-architecture-and-clock-tower-in-ghent-30223875/) by [Danique Veldhuis](https://www.instagram.com/Shotsbydaniqux)

</details>

The images in `thumbnails/` are from Pexels and are licensed under the [Pexels License](https://www.pexels.com/license/), not GPL.

## Features
- All the official Rose Pine palettes (Rose Pine, Moon, Dawn)
- Multithreaded for quick processing of large images
- Ability to transform into all three palettes at once
- Tints the image toward the palette by default, with an option to replace every color instead
- Bulk transform of many files or whole directories, optionally recursive, with several images processed in parallel

## Features to add
- User defined themes

## Installation
Requires a [Rust toolchain](https://rustup.rs/), version 1.88 or newer.

```sh
cargo install pineforge
```

This puts `pineforge` in `~/.cargo/bin`, which rustup adds to your `PATH`.

### From source
```sh
git clone https://github.com/antste0/pineforge
cd pineforge
cargo build --release
```

The binary ends up in `target/release/pineforge`.

## Usage
Supported formats are JPEG, PNG and WebP.

The examples assume `pineforge` is on your `PATH`.
When built from source, run `./target/release/pineforge` instead, or install it with `cargo install --path .`.

```sh
pineforge -i photo.jpg
pineforge -i photo.jpg -o out.png -p m
pineforge -i photo.jpg --all
pineforge -i photo.png --no-dither
pineforge -i *.jpg -o out/
```


| Option | Description |
| --- | --- |
| `-i`, `--input <file>...` | Images or directories to transform (required) |
| `-o`, `--output <path>` | Output file or directory, defaults to `<name>_rosepine.<ext>` next to the input |
| `-r`, `--recursive` | Also go through subdirectories of input directories |
| `-p`, `--palette <r\|m\|d>` | `r` Rose Pine (default), `m` Moon, `d` Dawn |
| `--all` | Get all 3 palettes as an output |
| `--strength <0-1>` | How strongly the colors move toward the palette, defaults to `0.7` |
| `--softness <n>` | How many nearby palette colors get blended, defaults to `0.02`, larger values give smoother and grayer results |
| `--keep-lightness` | Keep the original brightness and change only hue and saturation |
| `--no-soft` | Replace every pixel with one of the 15 palette colors instead of tinting |
| `--no-dither` | Like `--no-soft` but without Floyd-Steinberg dithering, better for flat graphics, logos and pixel art |
| `-j`, `--jobs <n>` | How many threads to use, also the most images processed at once, defaults to the number of CPU cores |

By default each pixel is blended toward the palette colors closest to it, so the output isn't limited to 15 colors.
`--strength`, `--softness` and `--keep-lightness` can't be combined with `--no-soft` or `--no-dither`.

`--all` writes `<name>_rosepine_main.<ext>`, `<name>_rosepine_moon.<ext>` and `<name>_rosepine_dawn.<ext>`. Mutually exclusive with `-p`.
Given `-o out.png`, the outputs are named `out_rosepine_main.png`, `out_rosepine_moon.png` and `out_rosepine_dawn.png`.

`-o` can also be a directory, every output then gets its default name inside it.
With several inputs or an input directory it has to be an existing directory, with a single file it's a directory when it already exists or ends with `/`.

Outputs of earlier runs (names ending with `_rosepine`, `_rosepine_main`, `_rosepine_moon` or `_rosepine_dawn`) are skipped, rename a file to transform it anyway.
