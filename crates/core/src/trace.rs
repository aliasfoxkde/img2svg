use crate::error::{Error, Result};
use crate::preprocess::Prepared;
use crate::settings::Settings;
use crate::svg::write_number;
use std::fmt::Write;
use vtracer::ir::{MultiPath, PathCmd};
use vtracer::{ColorImage, FitMode};

pub struct Traced {
    pub svg: String,
    pub width: u32,
    pub height: u32,
    pub path_count: usize,
}

/// Pick an RGB sentinel color farthest from every color in `palette` so
/// VTracer does not trace transparent `[0, 0, 0, 0]` background pixels as
/// solid `#000000` borders around shapes.
pub(crate) fn transparent_sentinel(palette: &[[u8; 3]]) -> [u8; 3] {
    const CANDIDATES: [[u8; 3]; 8] = [
        [255, 0, 255],
        [0, 255, 255],
        [255, 255, 0],
        [255, 0, 0],
        [0, 255, 0],
        [0, 0, 255],
        [255, 255, 255],
        [0, 0, 0],
    ];
    CANDIDATES
        .into_iter()
        .max_by_key(|candidate| {
            palette
                .iter()
                .map(|color| {
                    let dr = candidate[0] as i32 - color[0] as i32;
                    let dg = candidate[1] as i32 - color[1] as i32;
                    let db = candidate[2] as i32 - color[2] as i32;
                    (dr * dr + dg * dg + db * db) as u32
                })
                .min()
                .unwrap_or(u32::MAX)
        })
        .unwrap_or([255, 0, 255])
}

fn color_distance_sq(a: [u8; 3], b: [u8; 3]) -> u32 {
    let dr = a[0] as i32 - b[0] as i32;
    let dg = a[1] as i32 - b[1] as i32;
    let db = a[2] as i32 - b[2] as i32;
    (dr * dr + dg * dg + db * db) as u32
}

pub(crate) fn is_sentinel_color(color: [u8; 3], sentinel: [u8; 3], palette: &[[u8; 3]]) -> bool {
    let sentinel_dist = color_distance_sq(color, sentinel);
    if sentinel_dist <= 48 {
        return true;
    }
    // Only reject slightly drifted sentinel fills when the sentinel is a
    // saturated chroma key (never pure black or white, so real dark/light
    // outlines are always preserved).
    let is_neutral = sentinel == [0, 0, 0] || sentinel == [255, 255, 255];
    if is_neutral {
        return false;
    }
    let nearest_palette_dist = palette
        .iter()
        .map(|candidate| color_distance_sq(color, *candidate))
        .min()
        .unwrap_or(u32::MAX);
    sentinel_dist <= 18 * 18 && sentinel_dist < nearest_palette_dist
}

pub(crate) fn nearest_palette_color(color: [u8; 3], palette: &[[u8; 3]]) -> [u8; 3] {
    palette
        .iter()
        .copied()
        .min_by_key(|candidate| color_distance_sq(color, *candidate))
        .unwrap_or(color)
}

/// Append a traced shape's subpaths as absolute SVG path data directly into `out`.
pub(crate) fn write_path_into(out: &mut String, path: &MultiPath) {
    for sub in &path.subpaths {
        for cmd in &sub.commands {
            match *cmd {
                PathCmd::MoveTo(p) => {
                    out.push('M');
                    write_number(out, p.x);
                    out.push(' ');
                    write_number(out, p.y);
                }
                PathCmd::LineTo(p) => {
                    out.push('L');
                    write_number(out, p.x);
                    out.push(' ');
                    write_number(out, p.y);
                }
                PathCmd::CubicTo(c1, c2, e) => {
                    out.push('C');
                    write_number(out, c1.x);
                    out.push(' ');
                    write_number(out, c1.y);
                    out.push(' ');
                    write_number(out, c2.x);
                    out.push(' ');
                    write_number(out, c2.y);
                    out.push(' ');
                    write_number(out, e.x);
                    out.push(' ');
                    write_number(out, e.y);
                }
                PathCmd::Close => out.push('Z'),
            }
        }
    }
}

/// Encode a traced shape's subpaths as absolute SVG path data.
pub(crate) fn encode_path(path: &MultiPath) -> String {
    let mut out = String::new();
    write_path_into(&mut out, path);
    out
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
    let has_transparency = prepared
        .image
        .data
        .as_chunks::<4>()
        .0
        .iter()
        .any(|p| p[3] < 16);
    let sentinel = has_transparency.then(|| transparent_sentinel(&prepared.palette));
    let mut pixels = prepared.image.data;
    if let Some(key) = sentinel {
        for pixel in pixels.as_chunks_mut::<4>().0 {
            if pixel[3] < 16 {
                pixel[0] = key[0];
                pixel[1] = key[1];
                pixel[2] = key[2];
                pixel[3] = 255;
            }
        }
    }
    let color_image = ColorImage {
        pixels,
        width,
        height,
    };
    let config = vtracer::Config {
        clustering: vtracer::Clustering::ColorCluster,
        hierarchical: vtracer::Hierarchical::Cutout,
        filter_speckle: settings.simplify as usize,
        color_precision: 8,
        layer_difference: 1,
        mode: FitMode::Spline,
        corner_threshold: (80 - settings.smoothing as i32).clamp(1, 180),
        length_threshold: 4.0,
        max_iterations: 10,
        splice_threshold: 45,
        path_precision: Some(2),
        ..Default::default()
    };
    let pipeline = config
        .build()
        .map_err(|error| Error::Trace(error.to_string()))?;
    let doc = pipeline
        .run(&color_image)
        .map_err(|error| Error::Trace(error.to_string()))?;

    let mut svg = String::with_capacity(doc.shapes.len() * 128 + 128);
    let _ = write!(
        svg,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\" viewBox=\"0 0 {width} {height}\">"
    );
    let mut path_count = 0;
    for shape in doc.shapes {
        let color = shape.paint.color();
        if let Some(key) = sentinel {
            if is_sentinel_color([color.r, color.g, color.b], key, &prepared.palette) {
                continue;
            }
        }
        // VTracer slightly shifts RGB values per region when merging layers;
        // snapping back to the prepared palette keeps distinct vivid colors
        // from being crowded out by near-duplicate background shades.
        let snapped = nearest_palette_color([color.r, color.g, color.b], &prepared.palette);
        svg.push_str("<path d=\"");
        write_path_into(&mut svg, &shape.path);
        let _ = write!(
            svg,
            "\" fill=\"#{:02x}{:02x}{:02x}\"/>",
            snapped[0], snapped[1], snapped[2]
        );
        path_count += 1;
    }
    svg.push_str("</svg>");
    Ok(Traced {
        svg,
        width: width as u32,
        height: height as u32,
        path_count,
    })
}

/// Preprocess raw RGBA pixels and trace them.
pub fn vectorize(input: crate::preprocess::RgbaImage, settings: &Settings) -> Result<Traced> {
    if settings.tracer == crate::settings::Tracer::LayeredColor {
        return crate::layered::vectorize(input, settings);
    }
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
    fn max_color_layers_keeps_black_outline_geometry() {
        let (width, height) = (120usize, 80usize);
        let mut data = vec![0u8; width * height * 4];
        for y in 0..height {
            for x in 0..width {
                let border = (10..110).contains(&x)
                    && (10..70).contains(&y)
                    && (!(14..106).contains(&x) || !(14..66).contains(&y));
                let color = if border {
                    [0, 0, 0, 255]
                } else if (14..45).contains(&x) && (14..66).contains(&y) {
                    [220, 20, 20, 255]
                } else if (45..76).contains(&x) && (14..66).contains(&y) {
                    [20, 40, 220, 255]
                } else if (76..106).contains(&x) && (14..66).contains(&y) {
                    [20, 180, 60, 255]
                } else {
                    [245, 245, 245, 255]
                };
                let offset = (y * width + x) * 4;
                data[offset..offset + 4].copy_from_slice(&color);
            }
        }
        let image = RgbaImage::new(width, height, data).unwrap();
        let traced = vectorize(
            image,
            &Settings {
                tracer: crate::settings::Tracer::Vtracer,
                gradient_mode: crate::settings::GradientMode::Off,
                quantize_k: 5,
                simplify: 1,
                ..Settings::default()
            },
        )
        .unwrap();
        let rendered = crate::raster::rasterize(&traced.svg, 1).unwrap();
        let is_black = |x: usize, y: usize| {
            let offset = (y * rendered.width + x) * 4;
            rendered.data[offset..offset + 3]
                .iter()
                .all(|channel| *channel < 32)
        };

        assert!(traced.svg.contains("fill=\"#000000\""));
        assert!(is_black(12, 40));
        assert!(is_black(60, 12));
    }

    #[test]
    fn stronger_speckle_filter_drops_isolated_dots_and_keeps_main_shape() {
        let (width, height) = (120usize, 120usize);
        let mut data = vec![255u8; width * height * 4];
        for y in 30..90 {
            for x in 30..90 {
                let offset = (y * width + x) * 4;
                data[offset..offset + 4].copy_from_slice(&[220, 20, 20, 255]);
            }
        }
        for y in (8..112).step_by(12) {
            for x in (8..112).step_by(12) {
                if !(30..90).contains(&x) || !(30..90).contains(&y) {
                    for dy in 0..4 {
                        for dx in 0..4 {
                            let offset = ((y + dy) * width + x + dx) * 4;
                            data[offset..offset + 4].copy_from_slice(&[0, 0, 0, 255]);
                        }
                    }
                }
            }
        }
        let input = RgbaImage::new(width, height, data).unwrap();
        let trace = |simplify| {
            vectorize(
                input.clone(),
                &Settings {
                    tracer: crate::settings::Tracer::Vtracer,
                    gradient_mode: crate::settings::GradientMode::Off,
                    quantize_k: 4,
                    simplify,
                    ..Settings::default()
                },
            )
            .unwrap()
        };
        let detailed = trace(1);
        let filtered = trace(10);
        assert!(
            filtered.path_count < detailed.path_count,
            "filter threshold did not reduce paths: {} -> {}",
            detailed.path_count,
            filtered.path_count
        );
        assert!(filtered.svg.contains("#dc1414"));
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

    #[test]
    fn vtracer_does_not_turn_removed_background_into_black_border() {
        let traced = vectorize(
            square(),
            &Settings {
                remove_background: true,
                quantize_k: 2,
                ..Settings::default()
            },
        )
        .unwrap();
        assert!(
            !traced.svg.contains("#000000"),
            "removed background leaked as black fill: {}",
            traced.svg
        );
        assert!(traced.svg.contains("#dc1414"));
    }

    #[test]
    fn vtracer_snaps_shifted_colors_back_to_prepared_palette() {
        let palette = [[236, 136, 78], [206, 217, 194], [16, 16, 24]];
        assert_eq!(
            nearest_palette_color([230, 140, 82], &palette),
            [236, 136, 78]
        );
        assert_eq!(
            nearest_palette_color([200, 215, 190], &palette),
            [206, 217, 194]
        );
        assert_eq!(nearest_palette_color([22, 18, 28], &palette), [16, 16, 24]);
    }

    #[test]
    fn sentinel_rejection_keeps_real_dark_outlines_when_key_is_black() {
        let palette = [[236u8, 136, 78], [206, 217, 194], [60, 40, 30]];
        let key = [0, 0, 0];
        // Real dark charcoal outline must NOT be discarded as a drifted sentinel.
        assert!(!is_sentinel_color([16, 16, 20], key, &palette));
        assert!(is_sentinel_color([0, 0, 0], key, &palette));
    }

    #[test]
    fn sentinel_rejection_drops_drifted_edge_colors_closer_to_key_than_palette() {
        let palette = [[21u8, 43, 72], [241, 195, 109], [228, 126, 101]];
        let key = transparent_sentinel(&palette);
        let drifted = [
            key[0].saturating_sub(8),
            key[1].saturating_add(6),
            key[2].saturating_sub(8),
        ];
        assert!(is_sentinel_color(drifted, key, &palette));
        assert!(!is_sentinel_color([21, 43, 72], key, &palette));
        assert!(!is_sentinel_color([241, 195, 109], key, &palette));
    }
}
