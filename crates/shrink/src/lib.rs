//! Makes a smaller copy of a picture next to the original, which is only ever read.
//!
//! The copy keeps the format: a JPEG is saved again at a lower quality, a PNG is packed harder without losing
//! anything. Camera details such as the place a photo was taken are not carried over.

use std::fs::{self, OpenOptions};
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};

use image::codecs::jpeg::{JpegDecoder, JpegEncoder};
use image::codecs::png::{CompressionType, FilterType, PngDecoder, PngEncoder};
use image::{DynamicImage, ExtendedColorType, ImageDecoder, ImageEncoder};

/// Good enough that the difference is hard to see.
const JPEG_QUALITY: u8 = 80;
/// Light, balanced and smallest.
pub const LEVELS: [u8; 3] = [90, JPEG_QUALITY, 60];

pub use image::ImageFormat;

#[derive(Debug, PartialEq)]
pub enum Outcome {
    Saved {
        copy: PathBuf,
        before: u64,
        after: u64,
    },
    /// Saving it again would not make it smaller, so nothing was written.
    AlreadySmall,
}

/// The format of `path`, if it is one that can be made smaller, judged by its name.
pub fn format_of(path: &Path) -> Option<ImageFormat> {
    ImageFormat::from_path(path)
        .ok()
        .filter(|f| matches!(f, ImageFormat::Jpeg | ImageFormat::Png))
}

/// Writes a smaller copy of `path` beside it. The error is a sentence she can say.
pub fn shrink(path: &Path) -> Result<Outcome, String> {
    shrink_at(path, JPEG_QUALITY)
}

/// The size now, and the size of the copy at each of [`LEVELS`]. Writes nothing.
pub fn sizes(path: &Path) -> Result<(u64, [u64; 3]), String> {
    let format = format_of(path).ok_or("I can only make JPEG and PNG pictures smaller.")?;
    let original = fs::read(path).map_err(|_| "I couldn\u{2019}t open that picture.")?;
    let mut sizes = [0; 3];
    for (size, quality) in sizes.iter_mut().zip(LEVELS) {
        *size = encode(&original, format, quality)?.len() as u64;
    }
    Ok((original.len() as u64, sizes))
}

/// [`shrink`] with a chosen JPEG quality.
pub fn shrink_at(path: &Path, quality: u8) -> Result<Outcome, String> {
    let format = format_of(path).ok_or("I can only make JPEG and PNG pictures smaller.")?;
    let original = fs::read(path).map_err(|_| "I couldn\u{2019}t open that picture.")?;
    let smaller = encode(&original, format, quality)?;
    let (before, after) = (original.len() as u64, smaller.len() as u64);
    if after >= before {
        return Ok(Outcome::AlreadySmall);
    }
    let copy =
        save_beside(path, &smaller).map_err(|_| "I couldn\u{2019}t save the smaller copy.")?;
    Ok(Outcome::Saved {
        copy,
        before,
        after,
    })
}

fn encode(original: &[u8], format: ImageFormat, quality: u8) -> Result<Vec<u8>, String> {
    let broken = |_| "That picture looks damaged, or too big for me.".to_string();
    let mut out = Vec::new();
    if format == ImageFormat::Jpeg {
        let decoder = JpegDecoder::new(Cursor::new(original)).map_err(broken)?;
        // Turning print colours into screen colours would change how it looks.
        if decoder.original_color_type() == ExtendedColorType::Cmyk8 {
            return Err("That JPEG uses print colours, which I\u{2019}d spoil.".into());
        }
        write(decoder, JpegEncoder::new_with_quality(&mut out, quality)).map_err(broken)?;
    } else {
        let decoder = PngDecoder::new(Cursor::new(original)).map_err(broken)?;
        if decoder.is_apng().map_err(broken)? {
            return Err("That PNG moves, and I\u{2019}d only keep its first frame.".into());
        }
        let encoder =
            PngEncoder::new_with_quality(&mut out, CompressionType::Best, FilterType::Adaptive);
        write(decoder, encoder).map_err(broken)?;
    }
    Ok(out)
}

/// Saves the picture upright, keeping its colour profile.
fn write(mut decoder: impl ImageDecoder, mut encoder: impl ImageEncoder) -> image::ImageResult<()> {
    let turn = decoder.orientation()?;
    if let Some(profile) = decoder.icc_profile()? {
        // An encoder that cannot hold a profile still saves the picture.
        let _ = encoder.set_icc_profile(profile);
    }
    let mut picture = DynamicImage::from_decoder(decoder)?;
    picture.apply_orientation(turn);
    encoder.write_image(
        picture.as_bytes(),
        picture.width(),
        picture.height(),
        picture.color().into(),
    )
}

/// Writes "name (smaller).jpg", or "name (smaller 2).jpg" and so on. An existing file is never replaced.
fn save_beside(original: &Path, bytes: &[u8]) -> std::io::Result<PathBuf> {
    let stem = original.file_stem().unwrap_or_default().to_string_lossy();
    let ending = original.extension().unwrap_or_default().to_string_lossy();
    for number in 1..100 {
        let extra = if number == 1 {
            String::new()
        } else {
            format!(" {number}")
        };
        let copy = original.with_file_name(format!("{stem} (smaller{extra}).{ending}"));
        match OpenOptions::new().write(true).create_new(true).open(&copy) {
            Ok(mut file) => {
                if let Err(e) = file.write_all(bytes) {
                    drop(file);
                    // Half a picture is worse than none.
                    let _ = fs::remove_file(&copy);
                    return Err(e);
                }
                return Ok(copy);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    Err(std::io::ErrorKind::AlreadyExists.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of its own, so tests running together do not meet.
    fn folder(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("deskmuse-shrink-{name}-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn noisy() -> DynamicImage {
        DynamicImage::ImageRgb8(image::RgbImage::from_fn(64, 64, |x, y| {
            image::Rgb([(x * 37 + y * 91) as u8, (x * y) as u8, (x + y * 53) as u8])
        }))
    }

    #[test]
    fn a_jpeg_copy_is_smaller_and_nothing_is_replaced() {
        let dir = folder("jpeg");
        let photo = dir.join("photo.jpg");
        let mut bytes = Vec::new();
        noisy()
            .write_with_encoder(JpegEncoder::new_with_quality(&mut bytes, 100))
            .unwrap();
        fs::write(&photo, &bytes).unwrap();

        for name in ["photo (smaller).jpg", "photo (smaller 2).jpg"] {
            let Ok(Outcome::Saved {
                copy,
                before,
                after,
            }) = shrink(&photo)
            else {
                panic!("not saved");
            };
            assert_eq!(copy, dir.join(name));
            assert!(after < before);
            assert_eq!(image::open(copy).unwrap().width(), 64);
        }
        assert_eq!(fs::read(&photo).unwrap(), bytes);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_png_copy_has_the_same_pixels() {
        let dir = folder("png");
        let art = dir.join("art.png");
        let flat = DynamicImage::new_rgba8(200, 200);
        let mut bytes = Vec::new();
        let loose = PngEncoder::new_with_quality(
            &mut bytes,
            CompressionType::Uncompressed,
            FilterType::NoFilter,
        );
        flat.write_with_encoder(loose).unwrap();
        fs::write(&art, bytes).unwrap();

        let Ok(Outcome::Saved { copy, .. }) = shrink(&art) else {
            panic!("not saved");
        };
        assert_eq!(image::open(copy).unwrap().as_bytes(), flat.as_bytes());
        assert_eq!(
            shrink(&dir.join("art (smaller).png")),
            Ok(Outcome::AlreadySmall)
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn other_files_are_refused() {
        let dir = folder("other");
        fs::write(dir.join("fake.png"), "not a picture").unwrap();
        assert!(shrink(&dir.join("fake.png")).is_err());
        assert!(shrink(&dir.join("notes.txt")).is_err());
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        fs::remove_dir_all(dir).unwrap();
    }
}
