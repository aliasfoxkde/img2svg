/// JPEG XL codestream (`FF 0A`) or ISOBMFF container signature.
pub fn looks_like_jxl(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0xFF, 0x0A]) || (bytes.len() >= 12 && &bytes[4..8] == b"JXL ")
}

/// Decode JPEG XL bytes to RGBA8.
#[cfg(feature = "jxl")]
pub fn decode_jxl(bytes: &[u8]) -> crate::error::Result<crate::preprocess::RgbaImage> {
    use crate::error::Error;
    use jxl_oxide::PixelFormat;

    let image = jxl_oxide::JxlImage::builder()
        .read(bytes)
        .map_err(|error| Error::Decode(error.to_string()))?;
    let width = image.width() as usize;
    let height = image.height() as usize;
    let format = image.pixel_format();
    let render = image
        .render_frame(0)
        .map_err(|error| Error::Decode(error.to_string()))?;
    let frame = render.image_all_channels();
    let channels = frame.channels();
    let buffer = frame.buf();
    if width == 0 || height == 0 || buffer.len() < width * height * channels {
        return Err(Error::Decode("The JPEG XL frame is incomplete.".into()));
    }
    let mut data = Vec::with_capacity(width * height * 4);
    let to_byte = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    for pixel in buffer.chunks_exact(channels) {
        let (red, green, blue, alpha) = match format {
            PixelFormat::Gray => (pixel[0], pixel[0], pixel[0], 1.0),
            PixelFormat::Graya => (pixel[0], pixel[0], pixel[0], pixel[1]),
            PixelFormat::Rgb => (pixel[0], pixel[1], pixel[2], 1.0),
            PixelFormat::Rgba => (pixel[0], pixel[1], pixel[2], pixel[3]),
            PixelFormat::Cmyk | PixelFormat::Cmyka => {
                let black = pixel[3];
                (
                    (1.0 - pixel[0]) * (1.0 - black),
                    (1.0 - pixel[1]) * (1.0 - black),
                    (1.0 - pixel[2]) * (1.0 - black),
                    if format == PixelFormat::Cmyka { pixel[4] } else { 1.0 },
                )
            }
        };
        data.extend_from_slice(&[to_byte(red), to_byte(green), to_byte(blue), to_byte(alpha)]);
    }
    crate::preprocess::RgbaImage::new(width, height, data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_jxl_signatures() {
        assert!(looks_like_jxl(&[0xFF, 0x0A, 0x00]));
        let mut container = vec![0u8; 16];
        container[4..8].copy_from_slice(b"JXL ");
        assert!(looks_like_jxl(&container));
        assert!(!looks_like_jxl(b"\x89PNG"));
    }
}
