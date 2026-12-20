# Changelog

## 0.3.1

- Lower peak memory, the decoded image is freed right after conversion
- With `--no-soft`, dithering keeps the error for only two rows instead of the whole image
- Images without alpha are saved from the RGBA buffer converted in place, without a second copy
- 8-bit RGB input (most JPEGs and PNGs without alpha) is converted to RGBA in place too
- The memory limit for files processed at once follows the lower peak, so more images fit in parallel
- With `--all`, palettes of one image run at once only as far as `--jobs` and the memory limit allow, the rest wait for the earlier ones
    - With little free memory the palettes run one after another instead of all three at once
    - With `-j 2` the third palette waits for the first two, so a single image can take slightly longer
- The memory limit respects cgroup v2 limits, so in a container or a systemd service with `MemoryMax` a batch no longer runs out of memory
    - About 16 MiB of it is set aside for the program itself

Peak memory on a 27.28 MP photo, single palette.

| input | size on disk | mode | 0.3.0 | 0.3.1 |
|---|---|---|---|---|
| JPEG | 1.7 MiB | default | 264 MiB | 157 MiB |
| PNG | 13.5 MiB | default | 279 MiB | 157 MiB |
| PNG with alpha | 15.5 MiB | default | 261 MiB | 157 MiB |
| JPEG | 1.7 MiB | `--no-soft` | 499 MiB | 108 MiB |
| PNG | 13.5 MiB | `--no-soft` | 498 MiB | 158 MiB |
| PNG with alpha | 15.5 MiB | `--no-soft` | 525 MiB | 190 MiB |

Peak memory on the same photo with `--all`, highest of 5 runs pinned to 4 cores.

| input | size on disk | mode | 0.3.0 | 0.3.1 |
|---|---|---|---|---|
| JPEG | 1.7 MiB | default | 628 MiB | 543 MiB |
| PNG | 13.5 MiB | default | 659 MiB | 542 MiB |
| PNG with alpha | 15.5 MiB | default | 567 MiB | 568 MiB |
| JPEG | 1.7 MiB | `--no-soft` | 1331 MiB | 394 MiB |
| PNG | 13.5 MiB | `--no-soft` | 1331 MiB | 447 MiB |
| PNG with alpha | 15.5 MiB | `--no-soft` | 1357 MiB | 535 MiB |

The JPEG with `--all` in a cgroup with `MemoryMax`, peak memory and wall time, higher of 2 runs pinned to 4 cores.

| `MemoryMax` | 0.3.0 | 0.3.1 |
|---|---|---|
| 400 MiB | killed, no files saved | 236 MiB, 6.5s |
| 1 GiB | 629 MiB, 3.5s | 389 MiB, 4.8s |

With 1 GiB only two palettes run at once, the budget is half of the free memory and three need about 535 MiB.

## 0.3.0

- `-i` takes several files at once, so shell globs like `-i *.jpg` work
- `-i` also takes directories, every JPEG, PNG and WebP directly in them gets transformed, other files are skipped
- Added `-r`, `--recursive` to also go through subdirectories of input directories
- `-o` can be a directory, the outputs get their default names inside it
    - With several inputs or an input directory `-o` is always a directory
    - With a single file it counts as a directory when it already exists or ends with `/`
    - The directory has to exist, it isn't created
- Outputs of earlier runs (`_rosepine`, `_rosepine_main`, `_rosepine_moon`, `_rosepine_dawn`) are skipped, so running again on the same directory doesn't transform them a second time, rename a file to transform it anyway
    - A run where every input is an earlier output ends with an error instead of doing nothing
- Files with the same name from different directories that would be written to the same path in the `-o` directory are reported before anything is written
- Several files are processed in parallel
    - Added `-j`, `--jobs` to set the number of threads, defaults to the number of CPU cores
    - It also limits the threads used inside a single image and for `--all`
- Images processed at once are limited to about half of the available memory, so a batch of large photos doesn't run out of memory
- A file that fails no longer stops the others, the run ends with an error and how many files failed
- A warning is printed when an input directory has no images to transform

## 0.2.0

- Only JPEG, PNG and WebP are supported now for both input and output, dropping the other formats (GIF, BMP, TIFF, AVIF and others) cuts compile time
- Changed the default value of `--strength` to `0.7`
- Added more examples to README
- Colors are now computed once per unique color through a lookup table instead of for every individual pixel, this speeds up the default mode and `--no-dither`

Total CPU time on a 27.28 MP photo, ThinkPad with AMD Ryzen 5 PRO 2500U.

| mode | 0.1.1 | 0.2.0 |
|---|---|---|
| `--all` | 80.38s | 10.05s |
| single palette | 26.90s | 3.56s |
| `--no-dither` | 9.03s | 3.43s |
| `--no-soft` (no change in code) | 8.64s | 8.61s |
