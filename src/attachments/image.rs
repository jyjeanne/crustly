//! Decoding and normalising. Two formats are stored, PNG and JPEG, always at
//! the image's own size: small text is what makes a screenshot useful.

use super::{MAX_DECODE_BYTES, MAX_PIXELS, MAX_SIDE, MAX_STORED_BYTES};
use image::codecs::jpeg::JpegEncoder;
use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits, Rgba, RgbaImage};
use std::io::Cursor;

const PNG: &str = "image/png";
const JPEG: &str = "image/jpeg";
const JPEG_QUALITY: u8 = 92;

/// An image ready to be stored.
#[derive(Clone, PartialEq, Eq)]
pub struct Normalised {
    pub bytes: Vec<u8>,
    pub media_type: &'static str,
    pub width: u32,
    pub height: u32,
    /// What the user should know about the change, if there is one.
    pub notice: Option<String>,
}

/// Why an image was refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ImageError {
    #[error("not a PNG, JPEG, WebP or GIF image")]
    UnknownFormat,
    #[error("the image is damaged or incomplete")]
    Damaged,
    #[error("{width}×{height} is too large (at most {MAX_SIDE} pixels per side and 40 megapixels); crop it to the area in question")]
    TooManyPixels { width: u32, height: u32 },
    #[error("the image needs too much memory to decode")]
    TooMuchMemory,
    #[error(
        "the image is still larger than 7 MB after compression; crop it to the area in question"
    )]
    TooLarge,
}

impl From<image::ImageError> for ImageError {
    fn from(error: image::ImageError) -> Self {
        match error {
            image::ImageError::Limits(_) => Self::TooMuchMemory,
            _ => Self::Damaged,
        }
    }
}

fn check_size(width: u32, height: u32) -> Result<(), ImageError> {
    let pixels = u64::from(width) * u64::from(height);
    if width > MAX_SIDE || height > MAX_SIDE || pixels > MAX_PIXELS {
        return Err(ImageError::TooManyPixels { width, height });
    }
    Ok(())
}

/// The format of `bytes`, from their content.
fn format_of(bytes: &[u8]) -> Result<ImageFormat, ImageError> {
    match image::guess_format(bytes) {
        Ok(
            format @ (ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP | ImageFormat::Gif),
        ) => Ok(format),
        _ => Err(ImageError::UnknownFormat),
    }
}

/// Whether a file that starts with `bytes` is an image of a supported format.
pub fn is_image(start: &[u8]) -> bool {
    format_of(start).is_ok()
}

/// Decode an image whose size was checked first, from its header. Returns
/// the pixels, how to turn them upright, and whether EXIF data was present.
fn decode(
    bytes: &[u8],
    format: ImageFormat,
) -> Result<(DynamicImage, Orientation, bool), ImageError> {
    let (width, height) = ImageReader::with_format(Cursor::new(bytes), format).into_dimensions()?;
    check_size(width, height)?;

    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    let mut limits = Limits::default();
    limits.max_alloc = Some(MAX_DECODE_BYTES);
    reader.limits(limits);
    let mut decoder = reader.into_decoder()?;
    if decoder.total_bytes() > MAX_DECODE_BYTES {
        return Err(ImageError::TooMuchMemory);
    }
    let has_exif = decoder.exif_metadata()?.is_some();
    let orientation = decoder.orientation()?;
    Ok((DynamicImage::from_decoder(decoder)?, orientation, has_exif))
}

/// Check an image file and bring it to a form every provider accepts.
pub fn normalise(bytes: Vec<u8>) -> Result<Normalised, ImageError> {
    let format = format_of(&bytes)?;
    // Decoded in full whatever the format: that is what finds a truncated
    // file.
    let (mut image, orientation, has_exif) = decode(&bytes, format)?;
    let (bytes, media_type, notice) = match format {
        ImageFormat::Jpeg if has_exif => {
            // Without EXIF there is nothing left to say how to turn the
            // image, nor where it was taken.
            image.apply_orientation(orientation);
            (encode_jpeg(&image)?, JPEG, None)
        }
        ImageFormat::Jpeg => (bytes, JPEG, None),
        ImageFormat::Png => (bytes, PNG, None),
        ImageFormat::Gif => (
            encode_png(&image)?,
            PNG,
            Some("stored as PNG, first frame only".to_string()),
        ),
        _ => {
            image.apply_orientation(orientation);
            (encode_png(&image)?, PNG, Some("stored as PNG".to_string()))
        }
    };
    fit(bytes, media_type, &image, notice)
}

/// Raw RGBA pixels, as PNG.
pub fn from_pixels(width: u32, height: u32, rgba: Vec<u8>) -> Result<Normalised, ImageError> {
    check_size(width, height)?;
    let image = RgbaImage::from_raw(width, height, rgba)
        .filter(|i| i.width() > 0 && i.height() > 0)
        .map(DynamicImage::ImageRgba8)
        .ok_or(ImageError::Damaged)?;
    let bytes = encode_png(&image)?;
    fit(bytes, PNG, &image, None)
}

/// Encode as JPEG, at full size, what is too large to send.
fn fit(
    mut bytes: Vec<u8>,
    mut media_type: &'static str,
    image: &DynamicImage,
    mut notice: Option<String>,
) -> Result<Normalised, ImageError> {
    if bytes.len() > MAX_STORED_BYTES {
        bytes = encode_jpeg(image)?;
        media_type = JPEG;
        notice = Some("larger than 7 MB: stored as JPEG, at full size".to_string());
        if bytes.len() > MAX_STORED_BYTES {
            return Err(ImageError::TooLarge);
        }
    }
    Ok(Normalised {
        bytes,
        media_type,
        width: image.width(),
        height: image.height(),
        notice,
    })
}

fn encode_png(image: &DynamicImage) -> Result<Vec<u8>, ImageError> {
    let mut out = Cursor::new(Vec::new());
    image.write_to(&mut out, ImageFormat::Png)?;
    Ok(out.into_inner())
}

/// JPEG has no transparency: transparent areas become white, not whatever
/// colour they hide.
fn encode_jpeg(image: &DynamicImage) -> Result<Vec<u8>, ImageError> {
    let flat = if image.color().has_alpha() {
        let mut page =
            RgbaImage::from_pixel(image.width(), image.height(), Rgba([255, 255, 255, 255]));
        image::imageops::overlay(&mut page, &image.to_rgba8(), 0, 0);
        DynamicImage::ImageRgba8(page).into_rgb8()
    } else {
        image.to_rgb8()
    };
    let mut out = Vec::new();
    flat.write_with_encoder(JpegEncoder::new_with_quality(&mut out, JPEG_QUALITY))?;
    Ok(out)
}

/// The pixels of a stored image, for the preview.
pub fn open(bytes: &[u8]) -> Result<DynamicImage, ImageError> {
    decode(bytes, format_of(bytes)?).map(|(image, _, _)| image)
}

/// Whether two stored images show exactly the same pixels.
pub fn same_pixels(a: &[u8], b: &[u8]) -> bool {
    if a == b {
        return true;
    }
    match (open(a), open(b)) {
        (Ok(a), Ok(b)) => {
            (a.width(), a.height()) == (b.width(), b.height()) && a.to_rgba8() == b.to_rgba8()
        }
        _ => false,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use image::codecs::png::{CompressionType, FilterType, PngEncoder};

    fn gradient(width: u32, height: u32) -> DynamicImage {
        DynamicImage::ImageRgb8(image::RgbImage::from_fn(width, height, |x, y| {
            image::Rgb([x as u8, y as u8, (x ^ y) as u8])
        }))
    }

    pub(crate) fn encoded(width: u32, height: u32, format: ImageFormat) -> Vec<u8> {
        let mut out = Cursor::new(Vec::new());
        gradient(width, height).write_to(&mut out, format).unwrap();
        out.into_inner()
    }

    pub(crate) fn png(width: u32, height: u32) -> Vec<u8> {
        encoded(width, height, ImageFormat::Png)
    }

    pub(crate) fn jpeg(width: u32, height: u32) -> Vec<u8> {
        encoded(width, height, ImageFormat::Jpeg)
    }

    /// `jpeg` with an EXIF block: an orientation, and a GPS marker.
    fn with_exif(jpeg: &[u8], orientation: u8) -> Vec<u8> {
        let mut tiff = b"Exif\0\0II*\0\x08\0\0\0\x01\0".to_vec();
        tiff.extend([0x12, 0x01, 3, 0, 1, 0, 0, 0, orientation, 0, 0, 0]);
        tiff.extend([0, 0, 0, 0]);
        tiff.extend(b"GPS 48.8584N 2.2945E");
        let mut out = jpeg[..2].to_vec();
        out.extend([0xff, 0xe1]);
        out.extend(((tiff.len() + 2) as u16).to_be_bytes());
        out.extend(tiff);
        out.extend(&jpeg[2..]);
        out
    }

    #[test]
    fn every_format_becomes_png_or_jpeg() {
        for (format, media_type, kept) in [
            (ImageFormat::Png, PNG, true),
            (ImageFormat::Jpeg, JPEG, true),
            (ImageFormat::WebP, PNG, false),
            (ImageFormat::Gif, PNG, false),
        ] {
            let source = encoded(6, 4, format);
            let image = normalise(source.clone()).unwrap();
            assert_eq!(image.media_type, media_type, "{format:?}");
            assert_eq!((image.width, image.height), (6, 4));
            assert_eq!(image.bytes == source, kept, "{format:?}");
            assert_eq!(image.notice.is_none(), kept, "{format:?}");
        }
    }

    #[test]
    fn unusable_images_are_refused() {
        let refusal = |bytes: Vec<u8>| normalise(bytes).err().unwrap();
        assert_eq!(refusal(b"plain text".to_vec()), ImageError::UnknownFormat);
        assert_eq!(
            refusal(b"BM not wanted".to_vec()),
            ImageError::UnknownFormat
        );
        let mut cut = png(64, 64);
        cut.truncate(cut.len() / 2);
        assert_eq!(refusal(cut), ImageError::Damaged);
        assert!(matches!(
            refusal(png(MAX_SIDE + 1, 1)),
            ImageError::TooManyPixels { width: 8001, .. }
        ));
        assert!(matches!(
            check_size(7000, 7000),
            Err(ImageError::TooManyPixels { .. })
        ));
    }

    /// A 33-byte header claiming 60,000 × 60,000 is refused from the header.
    #[test]
    fn a_huge_claim_is_refused_before_decoding() {
        let mut bytes = png(1, 1);
        bytes[16..20].copy_from_slice(&60_000u32.to_be_bytes());
        bytes[20..24].copy_from_slice(&60_000u32.to_be_bytes());
        let mut crc = 0xffff_ffffu32;
        for byte in &bytes[12..29] {
            crc ^= u32::from(*byte);
            for _ in 0..8 {
                crc = (crc >> 1) ^ (0xedb8_8320 & (0u32.wrapping_sub(crc & 1)));
            }
        }
        bytes[29..33].copy_from_slice(&(!crc).to_be_bytes());
        assert_eq!(
            normalise(bytes).err().unwrap(),
            ImageError::TooManyPixels {
                width: 60_000,
                height: 60_000
            }
        );
    }

    #[test]
    fn a_rotated_jpeg_is_stored_upright_without_exif() {
        // Orientation 6: turn a quarter clockwise.
        let source = with_exif(&jpeg(32, 16), 6);
        let image = normalise(source).unwrap();
        assert_eq!((image.width, image.height), (16, 32));
        let holds = |needle: &[u8]| image.bytes.windows(needle.len()).any(|w| w == needle);
        assert!(!holds(b"Exif") && !holds(b"GPS"));
    }

    #[test]
    fn a_png_over_the_limit_becomes_a_jpeg_of_the_same_size() {
        // Barely compressible pixels, stored without compression.
        let (width, height) = (2000, 1600);
        let image = image::RgbImage::from_fn(width, height, |x, y| {
            image::Rgb([(x / 8) as u8, (y / 8) as u8, ((x + y) / 16) as u8])
        });
        let mut bytes = Vec::new();
        image
            .write_with_encoder(PngEncoder::new_with_quality(
                &mut bytes,
                CompressionType::Uncompressed,
                FilterType::NoFilter,
            ))
            .unwrap();
        assert!(bytes.len() > 9_000_000);
        let stored = normalise(bytes).unwrap();
        assert_eq!((stored.width, stored.height), (width, height));
        assert_eq!(stored.media_type, JPEG);
        assert!(stored.bytes.len() <= MAX_STORED_BYTES);
        assert!(stored.notice.unwrap().contains("full size"));
    }

    #[test]
    fn transparency_becomes_white_in_a_jpeg() {
        let clear = DynamicImage::ImageRgba8(RgbaImage::from_pixel(8, 8, Rgba([0, 0, 0, 0])));
        let jpeg = open(&encode_jpeg(&clear).unwrap()).unwrap().to_rgb8();
        assert!(jpeg.pixels().all(|p| p.0.iter().all(|c| *c > 250)));
    }

    #[test]
    fn pixels_are_compared_across_encodings() {
        let png = png(9, 9);
        let webp = encoded(9, 9, ImageFormat::WebP);
        assert!(same_pixels(&png, &normalise(webp).unwrap().bytes));
        assert!(!same_pixels(&png, &super::tests::png(9, 8)));
    }
}
