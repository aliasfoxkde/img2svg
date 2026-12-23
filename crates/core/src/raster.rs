use crate::error::{Error, Result};
use crate::export::ExportFormat;
use crate::preprocess::RgbaImage;
use image::ImageEncoder;

const MAX_EXPORT_PIXELS: u64 = 64_000_000;

/// Rasterize an SVG at `scale` using resvg, guarding the 64 MP export limit.
pub fn rasterize(svg: &str, scale: u32) -> Result<RgbaImage> {
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default(), &usvg::Resolvers::default())
        .map_err(|error| Error::Svg(error.to_string()))?;
    let size = tree.size();
    let width = (size.width() * scale as f32).round().max(1.0) as u32;
    let height = (size.height() * scale as f32).round().max(1.0) as u32;
    if width as u64 * height as u64 > MAX_EXPORT_PIXELS {
        return Err(Error::ExportTooLarge);
    }
    let mut pixmap = tiny_skia::Pixmap::new(width, height).ok_or(Error::ExportTooLarge)?;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale as f32, scale as f32),
        &mut pixmap.as_mut(),
    );
    RgbaImage::new(width as usize, height as usize, pixmap.data().to_vec())
}

fn flatten(rgba: &[u8]) -> Vec<u8> {
    let mut rgb = Vec::with_capacity(rgba.len() / 4 * 3);
    for pixel in rgba.as_chunks::<4>().0 {
        let alpha = pixel[3] as u16;
        for channel in &pixel[..3] {
            let value = (*channel as u16 * alpha + 255 * (255 - alpha)) / 255;
            rgb.push(value as u8);
        }
    }
    rgb
}

pub fn encode(svg: &str, format: ExportFormat, scale: u32) -> Result<Vec<u8>> {
    let image = rasterize(svg, scale)?;
    let (width, height) = (image.width as u32, image.height as u32);
    let mut out = Vec::new();
    match format {
        ExportFormat::Png => {
            image::codecs::png::PngEncoder::new(&mut out).write_image(
                &image.data,
                width,
                height,
                image::ExtendedColorType::Rgba8,
            )?;
        }
        ExportFormat::Jpg => {
            let rgb = flatten(&image.data);
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 95).write_image(
                &rgb,
                width,
                height,
                image::ExtendedColorType::Rgb8,
            )?;
        }
        ExportFormat::Webp => {
            image_webp::WebPEncoder::new(&mut out)
                .encode(&image.data, width, height, image_webp::ColorType::Rgba8)
                .map_err(|error| Error::Svg(error.to_string()))?;
        }
        ExportFormat::Tiff => {
            let mut cursor = std::io::Cursor::new(Vec::new());
            image::codecs::tiff::TiffEncoder::new(&mut cursor).write_image(
                &image.data,
                width,
                height,
                image::ExtendedColorType::Rgba8,
            )?;
            out = cursor.into_inner();
        }
        ExportFormat::Avif => {
            let pixels: Vec<rgb::RGBA<u8>> = image
                .data
                .as_chunks::<4>()
                .0
                .iter()
                .map(|pixel| rgb::RGBA::new(pixel[0], pixel[1], pixel[2], pixel[3]))
                .collect();
            let encoder = ravif::Encoder::new()
                .with_quality(80.0)
                .with_speed(8)
                .with_num_threads(Some(1));
            let encoded = encoder
                .encode_rgba(ravif::Img::new(&pixels, image.width, image.height))
                .map_err(|error| Error::Encode(error.to_string()))?;
            out = encoded.avif_file;
        }
        _ => return Err(Error::UnsupportedFormat(format.extension().into())),
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="6" viewBox="0 0 8 6"><rect width="8" height="6" fill="#00ff00"/><path d="M1 1 L7 5" stroke="#000" stroke-width="1"/></svg>"##;

    #[test]
    fn rasterizes_at_scale() {
        let image = rasterize(SVG, 2).unwrap();
        assert_eq!((image.width, image.height), (16, 12));
        assert_eq!(image.data[0..3], [0, 255, 0]);
    }

    #[test]
    fn rejects_oversized_scales() {
        let error = rasterize(SVG, 2000).unwrap_err();
        assert!(matches!(error, Error::ExportTooLarge));
    }

    #[test]
    fn encodes_tiff_and_avif_rasters() {
        let tiff = encode(SVG, crate::export::ExportFormat::Tiff, 1).unwrap();
        assert!(tiff.starts_with(b"II") || tiff.starts_with(b"MM"));
        let avif = encode(SVG, crate::export::ExportFormat::Avif, 1).unwrap();
        assert_eq!(&avif[4..8], b"ftyp");
        let image = rasterize(SVG, 1).unwrap();
        assert_eq!((image.width, image.height), (8, 6));
    }

    #[test]
    fn non_raster_formats_are_rejected_by_the_raster_encoder() {
        let error = encode(SVG, crate::export::ExportFormat::Svg, 1).unwrap_err();
        assert!(matches!(error, Error::UnsupportedFormat(_)));
    }

    #[test]
    fn rejects_malformed_svg() {
        assert!(matches!(rasterize("<svg", 1).unwrap_err(), Error::Svg(_)));
    }
}
