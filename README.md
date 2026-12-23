# Vinyl Coaster Label Generator

A small desktop app (Rust + [egui](https://github.com/emilk/egui)) that turns album covers into circular mini-vinyl labels with a centre hole, and lays them out on an A4 sheet ready to print at exact size.

Made for the 3D printed coasters in [Vinyl Record Coasters Collection & Storage Box](https://makerworld.com/en/models/2896481-vinyl-record-coasters-collection-storage-box) by Fixit7650 on MakerWorld. That model has a 0.4 mm recess in the centre of each coaster for a printed label, and the author provides ready-made label PDFs for a set of bands. This tool lets you make simple labels for any other album, but without the track listing and other info.
Pick some covers, adjust and crop, then print a full sheet of labels.

The sizes are configurable, so it also works for any other round label or sticker.

> This project is not affiliated with or endorsed by the coaster's designer or MakerWorld. It contains no part of the 3D model or the designer's label files.

## Label sizes for the coasters

From the model's description:

| Label | Diameter |
|---|---|
| Standard coaster label | 37 mm |
| Centre hole | 6 mm |
| Storage box cover label | 39 mm |

The defaults in the app (37 mm label, 6 mm hole) match the standard coaster label. For the optional box lid label, set the diameter to 39 mm and export it separately.

## Features

- Load covers in **AVIF, PNG, JPEG or WebP** (handy for images saved from Amazon listings, which are often AVIF)
- Configurable label diameter, centre hole size, gap, page margin and resolution (defaults: 37 mm, 6 mm, 3 mm, 5 mm, 300 dpi)
- Per-cover **zoom and pan** with a live preview, so you can move the artwork away from the hole or shrink it (padded with a white bacground)
- Antialiased circle and hole, with transparent corners
- Per-cover **copy count**
- Export each label as a transparent PNG with the resolution stored in the file
- Export an **A4 sheet** as a PDF or PNG, with the grid centred on the page. The PDF page size is derived from the dpi, so printing at 100% / Actual Size gives the exact physical size

## Build and run

You need a recent stable [Rust toolchain](https://rustup.rs/). AVIF decoding uses the system `dav1d` library through the `image` crate.

```bash
# Arch / CachyOS
sudo pacman -S dav1d pkgconf

# Debian / Ubuntu
sudo apt install libdav1d-dev pkg-config

git clone https://github.com/QuigonJohnn/vinyl-coaster-label-generator.git
cd vinyl-coaster-label-generator
cargo run --release
```

If you don't want the `dav1d` dependency, remove `avif-native` from the `image` features in `Cargo.toml`. You can then load PNG, JPEG and WebP, and convert AVIF files beforehand (for example with ImageMagick: `magick cover.avif cover.png`).

## Usage

1. Click **Add covers...** and pick one or more images.
2. Select a cover in the list and adjust **zoom**, **pan x** and **pan y** until the preview looks right. Zoom below 1.0 pads the artwork with white.
3. Set the number of copies for each cover (the `x` box next to its name).
4. Use **Export label PNGs...** for individual labels, or **Export A4 sheet (PDF/PNG)...** for a printable page.

The sidebar shows the label size in pixels and how many labels fit on one A4 page. At the default settings that gives room for 5 across and 7 down, for a total 35 labels.

## Printing

- Print the PDF at **100% / Actual Size**. Avoid "Fit to page" or "Scale to fit".
- Turn off any borderless or "expand" scaling setings in the printer options.
- Print one test sheet on plain paper first to confirm the dimnsions.
- Cut the labels out and glue/stick them into the recess in the centre of the coaster. The recess is only 0.4 mm deep, so thin stock works best.
- The coasters get used with drinks, so the model's author suggests waterproof paper, or glossy photo paper with a light coat of clear waterproof spray on the printed label only. The coaster itself needs no treatment.
- If you're using the NFC version, regular paper or vinyl sticker paper is fine over the tag, but metallic or foil would block the signal. Test through a finished label before printing a whole batch.

## How it works

For each cover the app scales the image to fill the label square (times the zoom), overlays it on a white canvas, then sets the alpha channel from a circle mask with the hole cut out, antialiased at the edges. The sheet is a white page at the chosen dpi, with labels composited on a centred grid. The PDF is a minimal single-page file, containing one compressed full-page RGB image.

Pixel sizes are `mm / 25.4 * dpi`, so a 37 mm label at 300 dpi is 437 px and a 6 mm hole is 71 px.

## Limitations

- A4 only, and only one page per export (labels beyond the page capacity are skipped, and the status bar says so)
- Everything is rasterised, so there are no vector cut lines
- Layout order is the order of the cover list
- One label size per run, so the 39 mm box lid label is a separate export from the 37 mm coaster labels

## The 3D model and album art

- **The coaster model** is the work of its designer and is published on MakerWorld under a Standard Digital File License, which doesn't allow redistributing the model or derivatives. This repository therefore doesn't include or link to any model files beyond the page above. Download the coasters and storage box from MakerWorld and check their licence before using them.
- **Cover artwork** belongs to its respective artists and labels. This repository contains no artwork. Make sure your use of any covers is appropriate for your purposes, for example personal, non-commercial novelty items.

## License
 
The code is released under the [MIT License](LICENSE). The license covers this code only, not the album artwork or the coaster 3D model, which have their own terms (see above).