use crate::error::{Error, Result};
use crate::preprocess::RgbaImage;

fn looks_like_svg(bytes: &[u8]) -> bool {
    let head = &bytes[..bytes.len().min(512)];
    let text = String::from_utf8_lossy(head);
    let text = text.trim_start();
    text.starts_with("<svg") || (text.starts_with("<?xml") && text.contains("<svg"))
}

fn decode_svg(bytes: &[u8]) -> Result<RgbaImage> {
    let text = std::str::from_utf8(bytes).map_err(|error| Error::Decode(error.to_string()))?;
    let tree = usvg::Tree::from_str(text, &usvg::Options::default(), &usvg::Resolvers::default())
        .map_err(|error| Error::Svg(error.to_string()))?;
    let size = tree.size();
    let width = size.width().round().max(1.0) as u32;
    let height = size.height().round().max(1.0) as u32;
    let mut pixmap = tiny_skia::Pixmap::new(width, height).ok_or(Error::InvalidDimensions)?;
    resvg::render(
        &tree,
        tiny_skia::Transform::identity(),
        &mut pixmap.as_mut(),
    );
    RgbaImage::new(width as usize, height as usize, pixmap.data().to_vec())
}

/// Decode PNG, JPEG, GIF, WebP, TIFF, SVG (and JPEG XL when the feature is
/// enabled) bytes into RGBA.
pub fn decode(bytes: &[u8]) -> Result<RgbaImage> {
    if looks_like_svg(bytes) {
        return decode_svg(bytes);
    }
    let reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|error| Error::Decode(error.to_string()))?;
    let image = reader
        .decode()
        .map_err(|error| Error::Decode(error.to_string()))?
        .to_rgba8();
    Ok(RgbaImage::from_buffer(image))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::ImageEncoder;

    fn png() -> Vec<u8> {
        let pixels = vec![255u8, 0, 0, 255, 0, 255, 0, 255];
        let mut out = Vec::new();
        image::codecs::png::PngEncoder::new(&mut out)
            .write_image(&pixels, 2, 1, image::ExtendedColorType::Rgba8)
            .unwrap();
        out
    }

    #[test]
    fn decodes_png() {
        let image = decode(&png()).unwrap();
        assert_eq!((image.width, image.height), (2, 1));
        assert_eq!(image.data, vec![255, 0, 0, 255, 0, 255, 0, 255]);
    }

    #[test]
    fn decodes_svg() {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="3"><rect width="4" height="3" fill="#ff0000"/></svg>"##;
        let image = decode(svg).unwrap();
        assert_eq!((image.width, image.height), (4, 3));
        assert_eq!(image.data[..4], [255, 0, 0, 255]);
    }

    #[test]
    fn rejects_garbage() {
        assert!(decode(b"not an image").is_err());
    }

    #[test]
    fn decodes_xml_prefixed_svg() {
        let svg = br##"<?xml version="1.0"?><svg xmlns="http://www.w3.org/2000/svg" width="2" height="2"><rect width="2" height="2" fill="#00ff00"/></svg>"##;
        let image = decode(svg).unwrap();
        assert_eq!((image.width, image.height), (2, 2));
    }

    #[test]
    fn rejects_malformed_svg() {
        assert!(matches!(decode(b"<svg><rect\""), Err(Error::Svg(_))));
    }
}
