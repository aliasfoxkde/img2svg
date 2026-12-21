use crate::error::{Error, Result};
use crate::preprocess::Prepared;
use crate::settings::Settings;
use crate::svg::offset_path_data;
use visioncortex::{ColorImage, PathSimplifyMode};

pub struct Traced {
    pub svg: String,
    pub width: u32,
    pub height: u32,
    pub path_count: usize,
}

/// Run VTracer over a prepared image and normalize the result into a
/// standalone SVG document with a viewBox and absolute path coordinates.
pub fn trace(prepared: Prepared, settings: &Settings) -> Result<Traced> {
    let settings = settings.clamped();
    let width = prepared.image.width;
    let height = prepared.image.height;
    if let Some(gradient) = prepared.gradient.as_ref() {
        let svg = gradient.to_svg(width as u32, height as u32);
        return Ok(Traced {
            svg,
            width: width as u32,
            height: height as u32,
            path_count: 1,
        });
    }
    let color_image = ColorImage {
        pixels: prepared.image.data,
        width,
        height,
    };
    let config = vtracer::Config {
        color_mode: vtracer::ColorMode::Color,
        hierarchical: vtracer::Hierarchical::Cutout,
        filter_speckle: settings.simplify as usize,
        color_precision: 8,
        layer_difference: 1,
        mode: PathSimplifyMode::Spline,
        corner_threshold: (80 - settings.smoothing as i32).clamp(1, 180),
        length_threshold: 4.0,
        max_iterations: 10,
        splice_threshold: 45,
        path_precision: Some(2),
    };
    let traced = vtracer::convert(color_image, config).map_err(Error::Trace)?;

    let mut body = String::new();
    let mut path_count = 0;
    for path in traced.paths {
        let (data, offset) =
            path.path
                .to_svg_string(true, visioncortex::PointF64::new(0.0, 0.0), Some(2));
        let data = offset_path_data(&data, offset.x, offset.y)?;
        let color = path.color;
        body.push_str(&format!(
            "<path d=\"{data}\" fill=\"#{:02x}{:02x}{:02x}\"/>",
            color.r, color.g, color.b
        ));
        path_count += 1;
    }
    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\" viewBox=\"0 0 {width} {height}\">{body}</svg>"
    );
    Ok(Traced {
        svg,
        width: width as u32,
        height: height as u32,
        path_count,
    })
}

/// Preprocess raw RGBA pixels and trace them.
pub fn vectorize(input: crate::preprocess::RgbaImage, settings: &Settings) -> Result<Traced> {
    trace(crate::preprocess::prepare(input, settings)?, settings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preprocess::RgbaImage;

    fn square() -> RgbaImage {
        let (width, height) = (40, 40);
        let mut data = vec![255u8; width * height * 4];
        for y in 8..32 {
            for x in 8..32 {
                let offset = (y * width + x) * 4;
                data[offset..offset + 4].copy_from_slice(&[220, 20, 20, 255]);
            }
        }
        RgbaImage::new(width, height, data).unwrap()
    }

    #[test]
    fn traces_a_square_into_an_svg_document() {
        let traced = vectorize(square(), &Settings::default()).unwrap();
        assert_eq!((traced.width, traced.height), (40, 40));
        assert!(traced.path_count >= 1);
        assert!(traced
            .svg
            .starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\""));
        assert!(traced.svg.contains("viewBox=\"0 0 40 40\""));
        assert!(traced.svg.contains("<path d="));
        assert!(traced.svg.ends_with("</svg>"));
    }

    #[test]
    fn rejects_a_fully_transparent_image() {
        let image = RgbaImage::new(4, 4, vec![0; 4 * 4 * 4]).unwrap();
        assert!(matches!(
            vectorize(image, &Settings::default()),
            Err(Error::EmptyImage)
        ));
    }

    #[test]
    fn emits_a_real_gradient_for_a_smooth_ramp() {
        let (width, height) = (64usize, 32usize);
        let mut data = Vec::with_capacity(width * height * 4);
        for _y in 0..height {
            for x in 0..width {
                let value = (x * 255 / (width - 1)) as u8;
                data.extend_from_slice(&[value, 40, 255 - value, 255]);
            }
        }
        let traced = vectorize(
            RgbaImage::new(width, height, data).unwrap(),
            &Settings::default(),
        )
        .unwrap();
        assert!(traced.svg.contains("<linearGradient"));
        assert!(traced.svg.contains("stop-color"));
        assert!(!traced.svg.contains("<path"));
    }

    #[test]
    fn traces_in_monochrome() {
        let traced = vectorize(
            square(),
            &Settings {
                monochrome: true,
                quantize_k: 3,
                ..Settings::default()
            },
        )
        .unwrap();
        assert!(traced.svg.contains("<path d="));
    }
}
