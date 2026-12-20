//! Reads a picture of any size and the usual kinds, and makes it one that the daemon accepts.
//!
//! The decoders are written in Rust, because a picture may come from anywhere.

use base64::{Engine, prelude::BASE64_STANDARD};
use image::{
    DynamicImage, ImageDecoder, ImageError, ImageFormat, ImageReader, Limits, RgbaImage,
    imageops::FilterType,
};
use pumpface_screen::{Pixmap, check_png, guard};
use std::{
    error::Error,
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    io::Cursor,
    path::Path,
};

/// The longest side that is kept: twice the panel's, so that there is something to zoom in on.
const MAX_SIDE: u32 = 2560;
/// What is read at all.
const MAX_FILE_BYTES: u64 = 256 * 1024 * 1024;
const MAX_FILE_SIDE: u32 = 20_000;
const MAX_MEMORY: u64 = 1024 * 1024 * 1024;

/// A picture that is ready to go behind the widgets.
pub struct Picture {
    /// The file name it gets in the layout's folder. Different pictures have different names.
    pub name: String,
    pub pixels: Pixmap,
}

/// Reads a JPEG, PNG or WebP file. The file itself is never changed.
pub fn read(file: &Path) -> Result<Picture, Box<dyn Error>> {
    let found = fs::metadata(file)?;
    if !found.is_file() || found.len() > MAX_FILE_BYTES {
        return Err("not a file, or too large".into());
    }
    let bytes = fs::read(file)?;
    check_png(&bytes)?;
    let image = guard(|| decode(&bytes))??.into_rgba8();

    let mut hash = DefaultHasher::new();
    (image.width(), image.as_raw()).hash(&mut hash);
    let name = format!("{}-{:016x}.png", plain_name(file), hash.finish());
    Ok(Picture { name, pixels: pixmap(&image)? })
}

/// The picture, upright and not larger than needed.
fn decode(bytes: &[u8]) -> Result<DynamicImage, ImageError> {
    let mut reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_FILE_SIDE);
    limits.max_image_height = Some(MAX_FILE_SIDE);
    limits.max_alloc = Some(MAX_MEMORY);
    reader.limits(limits);
    let mut decoder = reader.into_decoder()?;
    // Phones store a picture as the sensor saw it, and how to turn it.
    let orientation = decoder.orientation()?;
    let mut image = DynamicImage::from_decoder(decoder)?;
    image.apply_orientation(orientation);
    if image.width().max(image.height()) > MAX_SIDE {
        image = image.resize(MAX_SIDE, MAX_SIDE, FilterType::CatmullRom);
    }
    Ok(image)
}

/// The start of the file's name, with only what a layout may contain.
fn plain_name(file: &Path) -> String {
    let stem = file.file_stem().unwrap_or_default().to_string_lossy().to_lowercase();
    let name: String =
        stem.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).take(32).collect();
    let name = name.trim_matches('-');
    if name.is_empty() { "picture".into() } else { name.into() }
}

fn pixmap(image: &RgbaImage) -> Result<Pixmap, Box<dyn Error>> {
    let mut pixmap = Pixmap::new(image.width(), image.height()).ok_or("the picture is empty")?;
    for (to, from) in pixmap.data_mut().as_chunks_mut::<4>().0.iter_mut().zip(image.pixels()) {
        let [r, g, b, a] = from.0;
        let times = |c: u8| u8::try_from((u16::from(c) * u16::from(a) + 127) / 255).unwrap_or(a);
        *to = [times(r), times(g), times(b), a];
    }
    Ok(pixmap)
}

/// A small copy, as an address that a window can show without a file.
pub fn thumbnail(picture: &Pixmap, side: u32) -> Option<String> {
    let colours = picture.pixels().iter().flat_map(|p| {
        let c = p.demultiply();
        [c.red(), c.green(), c.blue(), c.alpha()]
    });
    let image = RgbaImage::from_raw(picture.width(), picture.height(), colours.collect())?;
    let image = DynamicImage::from(image);
    let small =
        if image.width().max(image.height()) > side { image.thumbnail(side, side) } else { image };
    let mut png = Cursor::new(Vec::new());
    small.write_to(&mut png, ImageFormat::Png).ok()?;
    Some(format!("data:image/png;base64,{}", BASE64_STANDARD.encode(png.into_inner())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn write(name: &str, image: &DynamicImage) -> (tempfile::TempDir, std::path::PathBuf) {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(name);
        image.save(&file).unwrap();
        (folder, file)
    }

    #[test]
    fn makes_large_pictures_smaller_and_keeps_the_shape() {
        let (_folder, file) = write("Min ferie, Åre!.jpg", &DynamicImage::new_rgb8(4000, 1000));
        let picture = read(&file).unwrap();
        assert_eq!((picture.pixels.width(), picture.pixels.height()), (2560, 640));
        assert!(picture.name.starts_with("min-ferie---re-"), "{}", picture.name);
        let other = read(&write("x.webp", &DynamicImage::new_rgba8(3, 2)).1).unwrap();
        assert_eq!((other.pixels.width(), other.pixels.height()), (3, 2));
        assert_ne!(picture.name, other.name);
    }

    #[test]
    fn turns_a_phone_picture_the_right_way_up() {
        let (_folder, file) = write("phone.jpg", &DynamicImage::new_rgb8(40, 20));
        let mut jpeg = fs::read(&file).unwrap();
        // An Exif block that says: turn it a quarter to the right (orientation 6).
        let mut exif = b"\xff\xe1\x00\x22Exif\0\0MM\x00\x2a\x00\x00\x00\x08\x00\x01".to_vec();
        exif.extend(b"\x01\x12\x00\x03\x00\x00\x00\x01\x00\x06\x00\x00\x00\x00\x00\x00");
        jpeg.splice(2..2, exif);
        fs::write(&file, jpeg).unwrap();
        let picture = read(&file).unwrap();
        assert_eq!((picture.pixels.width(), picture.pixels.height()), (20, 40));
    }

    #[test]
    fn keeps_transparent_colours() {
        let image = RgbaImage::from_pixel(2, 2, Rgba([200, 100, 0, 128]));
        let pixels = read(&write("a.png", &image.into()).1).unwrap().pixels;
        let p = pixels.pixel(0, 0).unwrap();
        assert_eq!((p.red(), p.green(), p.blue(), p.alpha()), (100, 50, 0, 128));
        assert!(thumbnail(&pixels, 500).unwrap().starts_with("data:image/png;base64,iVBOR"));
    }

    #[test]
    fn refuses_what_is_not_a_picture() {
        let folder = tempfile::tempdir().unwrap();
        assert!(read(folder.path()).is_err());
        assert!(read(&folder.path().join("missing.png")).is_err());
        let file = folder.path().join("text.png");
        let damaged = include_bytes!("../../screen/tests/data/bad-palette.png");
        for bytes in [&damaged[..], b"", b"hello", b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\xff\xff\xff\xff"]
        {
            fs::write(&file, bytes).unwrap();
            assert!(read(&file).is_err());
        }
    }
}
