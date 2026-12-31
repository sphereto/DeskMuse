//! Makes a changed copy of a picture next to the original, which is only ever read: smaller, half size, or in the
//! other format.
//!
//! The copy keeps the format: a JPEG is saved again at a lower quality, a PNG is packed harder without losing
//! anything. Camera details such as the place a photo was taken are not carried over.

use std::fs::{self, OpenOptions};
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};

use image::codecs::jpeg::{JpegDecoder, JpegEncoder};
use image::codecs::png::{CompressionType, FilterType, PngDecoder, PngEncoder};
use image::imageops::FilterType as FilterType3;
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

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Job {
    /// The same format in fewer bytes. Nothing is saved unless it really is smaller.
    Shrink,
    /// Half the width and half the height.
    Half,
    To(ImageFormat),
}

/// Does `job` on `path` and writes the result beside it. The error is a sentence she can say.
pub fn run(path: &Path, job: Job) -> Result<Outcome, String> {
    let (format, label) = match job {
        Job::Shrink => return shrink(path),
        Job::Half => (format_of(path), "half"),
        Job::To(to) => (Some(to), ""),
    };
    let from = format_of(path).ok_or("I can only work with JPEG and PNG pictures.")?;
    let to = format.ok_or("I can only work with JPEG and PNG pictures.")?;
    if matches!(job, Job::To(_)) && from == to {
        return Err("It is already that kind of picture.".into());
    }
    let original = fs::read(path).map_err(|_| "I couldn\u{2019}t open that picture.")?;
    let made = encode(&original, from, to, 90, job == Job::Half)?;
    let ending = match job {
        Job::To(ImageFormat::Png) => Some("png"),
        Job::To(_) => Some("jpg"),
        _ => None,
    };
    let copy =
        save_beside(path, &made, label, ending).map_err(|_| "I couldn\u{2019}t save the copy.")?;
    Ok(Outcome::Saved {
        copy,
        before: original.len() as u64,
        after: made.len() as u64,
    })
}

/// The pictures among `dropped`, looking one level into any folder.
pub fn pictures(dropped: &[PathBuf]) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for path in dropped {
        if path.is_dir() {
            let inside = fs::read_dir(path).into_iter().flatten().flatten();
            found.extend(inside.map(|e| e.path()).filter(|p| p.is_file()));
        } else {
            found.push(path.clone());
        }
    }
    found.retain(|p| format_of(p).is_some());
    found.sort();
    found
}

/// How a job went over several pictures.
#[derive(Debug, Default)]
pub struct Tally {
    pub saved: Vec<PathBuf>,
    /// Sizes of the pictures that got a copy, and of those copies.
    pub before: u64,
    pub after: u64,
    /// How many got no copy, and the last reason given for one that failed.
    pub left: usize,
    pub why: Option<String>,
}

pub fn run_all(pictures: &[PathBuf], job: Job) -> Tally {
    let mut tally = Tally::default();
    for picture in pictures {
        match run(picture, job) {
            Ok(Outcome::Saved {
                copy,
                before,
                after,
            }) => {
                tally.saved.push(copy);
                tally.before += before;
                tally.after += after;
            }
            Ok(Outcome::AlreadySmall) => tally.left += 1,
            Err(why) => {
                tally.left += 1;
                tally.why = Some(why);
            }
        }
    }
    tally
}

/// Writes a smaller copy of `path` beside it.
pub fn shrink(path: &Path) -> Result<Outcome, String> {
    shrink_at(path, JPEG_QUALITY)
}

/// The size now, and the size of the copy at each of [`LEVELS`]. Writes nothing.
pub fn sizes(path: &Path) -> Result<(u64, [u64; 3]), String> {
    let format = format_of(path).ok_or("I can only make JPEG and PNG pictures smaller.")?;
    let original = fs::read(path).map_err(|_| "I couldn\u{2019}t open that picture.")?;
    let mut sizes = [0; 3];
    for (size, quality) in sizes.iter_mut().zip(LEVELS) {
        *size = encode(&original, format, format, quality, false)?.len() as u64;
    }
    Ok((original.len() as u64, sizes))
}

/// [`shrink`] with a chosen JPEG quality.
pub fn shrink_at(path: &Path, quality: u8) -> Result<Outcome, String> {
    let format = format_of(path).ok_or("I can only make JPEG and PNG pictures smaller.")?;
    let original = fs::read(path).map_err(|_| "I couldn\u{2019}t open that picture.")?;
    let smaller = encode(&original, format, format, quality, false)?;
    let (before, after) = (original.len() as u64, smaller.len() as u64);
    if after >= before {
        return Ok(Outcome::AlreadySmall);
    }
    let copy = save_beside(path, &smaller, "smaller", None)
        .map_err(|_| "I couldn\u{2019}t save the smaller copy.")?;
    Ok(Outcome::Saved {
        copy,
        before,
        after,
    })
}

fn encode(
    original: &[u8],
    from: ImageFormat,
    to: ImageFormat,
    quality: u8,
    half: bool,
) -> Result<Vec<u8>, String> {
    let broken = |_| "That picture looks damaged, or too big for me.".to_string();
    let (picture, profile) = if from == ImageFormat::Jpeg {
        let decoder = JpegDecoder::new(Cursor::new(original)).map_err(broken)?;
        // Turning print colours into screen colours would change how it looks.
        if decoder.original_color_type() == ExtendedColorType::Cmyk8 {
            return Err("That JPEG uses print colours, which I\u{2019}d spoil.".into());
        }
        read(decoder).map_err(broken)?
    } else {
        let decoder = PngDecoder::new(Cursor::new(original)).map_err(broken)?;
        if decoder.is_apng().map_err(broken)? {
            return Err("That PNG moves, and I\u{2019}d only keep its first frame.".into());
        }
        read(decoder).map_err(broken)?
    };
    let picture = if half {
        picture.resize_exact(
            (picture.width() / 2).max(1),
            (picture.height() / 2).max(1),
            FilterType3::Lanczos3,
        )
    } else {
        picture
    };
    let mut out = Vec::new();
    if to == ImageFormat::Jpeg {
        let picture = flatten(picture);
        save(
            &picture,
            profile,
            JpegEncoder::new_with_quality(&mut out, quality),
        )
        .map_err(broken)?;
    } else {
        let encoder =
            PngEncoder::new_with_quality(&mut out, CompressionType::Best, FilterType::Adaptive);
        save(&picture, profile, encoder).map_err(broken)?;
    }
    Ok(out)
}

/// The picture turned upright, with its colour profile.
fn read(mut decoder: impl ImageDecoder) -> image::ImageResult<(DynamicImage, Option<Vec<u8>>)> {
    let turn = decoder.orientation()?;
    let profile = decoder.icc_profile()?;
    let mut picture = DynamicImage::from_decoder(decoder)?;
    picture.apply_orientation(turn);
    Ok((picture, profile))
}

/// JPEG has no see-through parts, so they are laid on white rather than left black.
fn flatten(picture: DynamicImage) -> DynamicImage {
    if !picture.color().has_alpha() {
        return picture;
    }
    let mut solid = image::RgbImage::new(picture.width(), picture.height());
    for (to, from) in solid.pixels_mut().zip(picture.to_rgba8().pixels()) {
        let [r, g, b, a] = from.0.map(u16::from);
        to.0 = [r, g, b].map(|c| ((c * a + 255 * (255 - a)) / 255) as u8);
    }
    DynamicImage::ImageRgb8(solid)
}

fn save(
    picture: &DynamicImage,
    profile: Option<Vec<u8>>,
    mut encoder: impl ImageEncoder,
) -> image::ImageResult<()> {
    if let Some(profile) = profile {
        // An encoder that cannot hold a profile still saves the picture.
        let _ = encoder.set_icc_profile(profile);
    }
    encoder.write_image(
        picture.as_bytes(),
        picture.width(),
        picture.height(),
        picture.color().into(),
    )
}

/// Writes "name (smaller).jpg", or "name (smaller 2).jpg" and so on. An existing file is never replaced.
fn save_beside(
    original: &Path,
    bytes: &[u8],
    label: &str,
    new_ending: Option<&str>,
) -> std::io::Result<PathBuf> {
    let stem = original.file_stem().unwrap_or_default().to_string_lossy();
    let kept = original.extension().unwrap_or_default().to_string_lossy();
    let ending = new_ending.unwrap_or(&kept);
    for number in 1..100 {
        // "name (half).png", "name (half 2).png"; a converted copy has no label: "name.png", "name (2).png".
        let tag = match (label, number) {
            ("", 1) => String::new(),
            ("", n) => format!(" ({n})"),
            (label, 1) => format!(" ({label})"),
            (label, n) => format!(" ({label} {n})"),
        };
        let copy = original.with_file_name(format!("{stem}{tag}.{ending}"));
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
    fn half_size_and_the_other_format() {
        let dir = folder("jobs");
        let art = dir.join("art.png");
        DynamicImage::new_rgba8(40, 20).save(&art).unwrap();
        let made = |job| match run(&art, job) {
            Ok(Outcome::Saved { copy, .. }) => copy,
            other => panic!("{other:?}"),
        };
        let half = made(Job::Half);
        assert_eq!(half, dir.join("art (half).png"));
        assert_eq!(image::open(half).unwrap().width(), 20);
        let jpeg = made(Job::To(ImageFormat::Jpeg));
        assert_eq!(jpeg, dir.join("art.jpg"));
        // See-through became white, not black.
        assert!(image::open(jpeg).unwrap().to_rgb8().get_pixel(0, 0).0[0] > 250);
        assert_eq!(made(Job::To(ImageFormat::Jpeg)), dir.join("art (2).jpg"));
        assert!(run(&art, Job::To(ImageFormat::Png)).is_err());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_folder_of_pictures_is_worked_through() {
        let dir = folder("many");
        DynamicImage::new_rgb8(10, 10)
            .save(dir.join("a.png"))
            .unwrap();
        fs::write(dir.join("b.png"), "broken").unwrap();
        fs::write(dir.join("notes.txt"), "hi").unwrap();

        let found = pictures(std::slice::from_ref(&dir));
        assert_eq!(found, [dir.join("a.png"), dir.join("b.png")]);
        let tally = run_all(&found, Job::Half);
        assert_eq!((tally.saved.len(), tally.left), (1, 1));
        assert!(tally.why.is_some());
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
