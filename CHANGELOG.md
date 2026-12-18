# Changelog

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
