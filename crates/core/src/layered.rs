//! Experimental region-first raster tracing with editable gradient fills.

use crate::error::{Error, Result};
use crate::gradient::{detect_region, Gradient, GradientKind, GradientOptions, RegionSample};
use crate::preprocess::{
    closest_index, color_distance_oklab, palette_for, prepare_source, rgb_to_oklab, RgbaImage,
};
use crate::settings::{Settings, Tracer};
use crate::svg::format_number;
use crate::trace::{
    encode_path, is_sentinel_color, nearest_palette_color, transparent_sentinel, Traced,
};
use std::collections::{HashMap, VecDeque};
use vtracer::{ColorImage, FitMode};

const REGION_EDGE_LIMIT: f64 = 18.0;
const GRADIENT_MIN_AREA: usize = 64;
const GRADIENT_SAMPLE_LIMIT: usize = 4096;

#[derive(Debug)]
struct Region {
    pixels: Vec<usize>,
    bounds: (usize, usize, usize, usize),
    gradient: Option<Gradient>,
}

fn color_distance(a: &[u8], b: &[u8]) -> f64 {
    color_distance_oklab([a[0], a[1], a[2]], [b[0], b[1], b[2]])
}

fn segment_regions(image: &RgbaImage) -> (Vec<u32>, Vec<Region>, Vec<[f32; 3]>) {
    let width = image.width;
    let height = image.height;
    let mut labels = vec![u32::MAX; width * height];
    // Cache perceptual colors once. Segmentation compares each pixel to up to
    // four neighbors, so repeating the nonlinear sRGB→OKLab transform here
    // dominated conversion time on photographic inputs.
    let labs: Vec<[f32; 3]> = image
        .data
        .as_chunks::<4>()
        .0
        .iter()
        .map(|pixel| {
            let lab = rgb_to_oklab([pixel[0], pixel[1], pixel[2]]);
            [
                lab[0] as f32 * 100.0,
                lab[1] as f32 * 100.0,
                lab[2] as f32 * 100.0,
            ]
        })
        .collect();
    let mut regions = Vec::new();
    let mut queue = VecDeque::new();
    for seed in 0..labels.len() {
        if labels[seed] != u32::MAX || image.data[seed * 4 + 3] < 16 {
            continue;
        }
        let id = regions.len() as u32;
        labels[seed] = id;
        queue.push_back(seed);
        let mut pixels = Vec::new();
        let mut min_x = width;
        let mut min_y = height;
        let mut max_x = 0;
        let mut max_y = 0;
        while let Some(index) = queue.pop_front() {
            pixels.push(index);
            let x = index % width;
            let y = index / width;
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
            let neighbors = [
                x.checked_sub(1).map(|nx| y * width + nx),
                (x + 1 < width).then_some(index + 1),
                y.checked_sub(1).map(|ny| ny * width + x),
                (y + 1 < height).then_some(index + width),
            ];
            for neighbor in neighbors.into_iter().flatten() {
                if labels[neighbor] != u32::MAX || image.data[neighbor * 4 + 3] < 16 {
                    continue;
                }
                let delta = labs[index]
                    .iter()
                    .zip(labs[neighbor].iter())
                    .map(|(a, b)| (a - b) * (a - b))
                    .sum::<f32>();
                if delta <= (REGION_EDGE_LIMIT * REGION_EDGE_LIMIT) as f32 {
                    labels[neighbor] = id;
                    queue.push_back(neighbor);
                }
            }
        }
        regions.push(Region {
            pixels,
            bounds: (min_x, min_y, max_x, max_y),
            gradient: None,
        });
    }
    (labels, regions, labs)
}

/// Reject step edges that accidentally remain connected through a soft or
/// antialiased transition. The fit itself is always sampled from region pixels.
fn has_crisp_internal_edge(
    image: &RgbaImage,
    labels: &[u32],
    labs: &[[f32; 3]],
    id: u32,
    region: &Region,
) -> bool {
    let width = image.width;
    let height = image.height;
    let first_tile_x = region.bounds.0 / 16;
    let first_tile_y = region.bounds.1 / 16;
    let tile_columns = region.bounds.2 / 16 - first_tile_x + 1;
    let tile_rows = region.bounds.3 / 16 - first_tile_y + 1;
    // Allocate only the tiles this region can touch. Full-frame buffers here
    // were being zeroed once for every gradient-eligible region.
    let mut tile_edges = vec![0usize; tile_columns * tile_rows];
    let mut tile_pairs = vec![0usize; tile_columns * tile_rows];
    let mut edges = 0usize;
    let mut pairs = 0usize;
    for &index in &region.pixels {
        let x = index % width;
        let y = index / width;
        let tile = (y / 16 - first_tile_y) * tile_columns + x / 16 - first_tile_x;
        for neighbor in [
            (x + 1 < width).then_some(index + 1),
            (y + 1 < height).then_some(index + width),
        ]
        .into_iter()
        .flatten()
        {
            if labels[neighbor] != id {
                continue;
            }
            pairs += 1;
            tile_pairs[tile] += 1;
            let delta = labs[index]
                .iter()
                .zip(labs[neighbor].iter())
                .map(|(a, b)| (a - b) * (a - b))
                .sum::<f32>();
            if delta > 36.0 {
                edges += 1;
                tile_edges[tile] += 1;
            }
        }
    }
    let global_rate = edges as f64 / pairs.max(1) as f64;
    let peak_tile_rate = tile_edges
        .iter()
        .zip(tile_pairs.iter())
        .map(|(edge, count)| *edge as f64 / (*count).max(1) as f64)
        .fold(0.0, f64::max);
    global_rate > 0.02 || peak_tile_rate > 0.03
}

fn region_gradient(
    image: &RgbaImage,
    labels: &[u32],
    labs: &[[f32; 3]],
    id: u32,
    region: &Region,
    options: GradientOptions,
) -> Option<Gradient> {
    if region.pixels.len() < GRADIENT_MIN_AREA
        || region.bounds.2.saturating_sub(region.bounds.0) < 8
        || region.bounds.3.saturating_sub(region.bounds.1) < 8
        || has_crisp_internal_edge(image, labels, labs, id, region)
    {
        return None;
    }
    let step = region.pixels.len().div_ceil(GRADIENT_SAMPLE_LIMIT).max(1);
    let samples: Vec<RegionSample> = region
        .pixels
        .iter()
        .step_by(step)
        .map(|index| {
            let x = index % image.width;
            let y = index / image.width;
            RegionSample {
                x: x as f64,
                y: y as f64,
                color: [
                    image.data[index * 4],
                    image.data[index * 4 + 1],
                    image.data[index * 4 + 2],
                ],
            }
        })
        .collect();
    let bounds = (
        region.bounds.0 as f64,
        region.bounds.1 as f64,
        region.bounds.2 as f64,
        region.bounds.3 as f64,
    );
    detect_region(&samples, bounds, options)
}

fn gradient_definition(id: &str, gradient: &Gradient) -> Option<String> {
    let stops: String = gradient
        .stops
        .iter()
        .map(|(offset, [red, green, blue])| {
            format!(
                "<stop offset=\"{}\" stop-color=\"#{red:02x}{green:02x}{blue:02x}\"/>",
                format_number(*offset)
            )
        })
        .collect();
    match gradient.kind {
        GradientKind::Linear { x1, y1, x2, y2 } => Some(format!(
            "<linearGradient id=\"{id}\" gradientUnits=\"userSpaceOnUse\" x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\">{stops}</linearGradient>",
            format_number(x1), format_number(y1), format_number(x2), format_number(y2)
        )),
        GradientKind::Radial { cx, cy, r } => Some(format!(
            "<radialGradient id=\"{id}\" gradientUnits=\"userSpaceOnUse\" cx=\"{}\" cy=\"{}\" r=\"{}\">{stops}</radialGradient>",
            format_number(cx), format_number(cy), format_number(r)
        )),
        GradientKind::Mesh { .. } => None,
    }
}

fn marker_color(
    index: &mut u32,
    reserved: &mut Vec<[u8; 3]>,
    sentinel: Option<[u8; 3]>,
) -> Option<[u8; 3]> {
    while *index < 0x00ff_ffff {
        let value = *index;
        *index += 1;
        let color = [(value >> 16) as u8, (value >> 8) as u8, value as u8];
        if !reserved.contains(&color)
            && sentinel.is_none_or(|key| color_distance(&color, &key) > 18.0)
        {
            reserved.push(color);
            return Some(color);
        }
    }
    None
}

/// Trace edge-aware connected regions before quantizing pixels not classified
/// as gradients. VTracer performs the shared-boundary geometry stage.
pub fn vectorize(input: RgbaImage, settings: &Settings) -> Result<Traced> {
    let settings = settings.clamped();
    if settings.tracer != Tracer::LayeredColor {
        return Err(Error::Trace("Layered Color tracer was not selected".into()));
    }
    let (mut image, _) = prepare_source(input, &settings)?;
    let (labels, mut regions, labs) = segment_regions(&image);
    let gradient_options = GradientOptions::from_settings(&settings);
    let mut gradient_by_marker = HashMap::<[u8; 3], String>::new();
    let mut gradient_defs = String::new();
    let mut palette_image = image.clone();
    for (id, region) in regions.iter_mut().enumerate() {
        region.gradient =
            region_gradient(&image, &labels, &labs, id as u32, region, gradient_options);
        if region.gradient.is_some() {
            for &pixel in &region.pixels {
                palette_image.data[pixel * 4 + 3] = 0;
            }
        }
    }
    let palette = palette_for(
        &palette_image,
        settings.quantize_k as usize,
        settings.palette_mode,
        settings.monochrome,
        settings.quantizer,
    );
    let has_solid_pixels = palette_image
        .data
        .as_chunks::<4>()
        .0
        .iter()
        .any(|pixel| pixel[3] >= 16);
    if has_solid_pixels && palette.is_empty() {
        return Err(Error::EmptyImage);
    }

    let has_transparency = image
        .data
        .as_chunks::<4>()
        .0
        .iter()
        .any(|pixel| pixel[3] < 16);
    let mut reserved_colors = palette.clone();
    let sentinel = has_transparency.then(|| transparent_sentinel(&reserved_colors));
    if let Some(sentinel) = sentinel {
        reserved_colors.push(sentinel);
    }
    let mut next_marker = 0u32;
    let mut gradient_ids = HashMap::<u32, String>::new();
    for (id, region) in regions.iter().enumerate() {
        let Some(gradient) = region.gradient.as_ref() else {
            continue;
        };
        let Some(marker) = marker_color(&mut next_marker, &mut reserved_colors, sentinel) else {
            continue;
        };
        let gradient_id = format!("layered-gradient-{id:05}");
        if let Some(definition) = gradient_definition(&gradient_id, gradient) {
            gradient_defs.push_str(&definition);
            gradient_by_marker.insert(marker, gradient_id.clone());
            gradient_ids.insert(id as u32, gradient_id);
            for &pixel in &region.pixels {
                image.data[pixel * 4..pixel * 4 + 4]
                    .copy_from_slice(&[marker[0], marker[1], marker[2], 255]);
            }
        }
    }

    for (index, assignment) in labels.iter().enumerate() {
        let pixel = &mut image.data[index * 4..index * 4 + 4];
        if pixel[3] < 16 || gradient_ids.contains_key(assignment) {
            continue;
        }
        if !palette.is_empty() {
            let color = palette[closest_index(pixel[0], pixel[1], pixel[2], &palette)];
            pixel.copy_from_slice(&[color[0], color[1], color[2], 255]);
        }
    }

    let mut pixels = image.data;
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
        width: image.width,
        height: image.height,
    };
    let config = vtracer::Config {
        clustering: vtracer::Clustering::ColorCluster,
        hierarchical: vtracer::Hierarchical::Cutout,
        filter_speckle: settings.simplify as usize,
        color_precision: 8,
        layer_difference: 0,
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

    let mut body = String::new();
    let mut path_count = 0usize;
    let all_colors: Vec<[u8; 3]> = reserved_colors;
    for shape in doc.shapes {
        let color = shape.paint.color();
        let rgb = [color.r, color.g, color.b];
        if let Some(key) = sentinel {
            if is_sentinel_color(rgb, key, &all_colors) {
                continue;
            }
        }
        let fill = gradient_by_marker
            .get(&rgb)
            .map(|id| format!("url(#{id})"))
            .unwrap_or_else(|| {
                let snapped = nearest_palette_color(rgb, &palette);
                format!("#{:02x}{:02x}{:02x}", snapped[0], snapped[1], snapped[2])
            });
        let data = encode_path(&shape.path);
        body.push_str(&format!(
            "<path id=\"layered-object-{path_count:05}\" d=\"{data}\" fill=\"{fill}\"/>"
        ));
        path_count += 1;
    }
    let definitions = if gradient_defs.is_empty() {
        String::new()
    } else {
        format!("<defs>{gradient_defs}</defs>")
    };
    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" viewBox=\"0 0 {} {}\">{definitions}{body}</svg>",
        image.width, image.height, image.width, image.height
    );
    Ok(Traced {
        svg,
        width: image.width as u32,
        height: image.height as u32,
        path_count,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::GradientMode;

    fn image(
        width: usize,
        height: usize,
        mut pixel: impl FnMut(usize, usize) -> [u8; 4],
    ) -> RgbaImage {
        let mut data = Vec::with_capacity(width * height * 4);
        for y in 0..height {
            for x in 0..width {
                data.extend_from_slice(&pixel(x, y));
            }
        }
        RgbaImage::new(width, height, data).unwrap()
    }

    fn settings() -> Settings {
        Settings {
            tracer: Tracer::LayeredColor,
            quantize_k: 8,
            simplify: 1,
            ..Settings::default()
        }
    }

    #[test]
    fn segmentation_keeps_a_smooth_ramp_as_one_region() {
        let ramp = image(128, 64, |x, _| {
            let amount = (x * 255 / 127) as u8;
            [amount, 20, 255 - amount, 255]
        });
        let (labels, regions, labs) = segment_regions(&ramp);
        assert_eq!(regions.len(), 1);
        assert!(region_gradient(
            &ramp,
            &labels,
            &labs,
            0,
            &regions[0],
            GradientOptions::from_settings(&settings())
        )
        .is_some());
    }

    #[test]
    fn a_soft_but_crisp_two_color_edge_is_not_misread_as_a_gradient() {
        let step = image(80, 48, |x, _| {
            if x < 40 {
                [10, 20, 30, 255]
            } else {
                [70, 20, 30, 255]
            }
        });
        let (labels, regions, labs) = segment_regions(&step);
        assert_eq!(regions.len(), 1, "fixture exercises the edge guard");
        assert!(region_gradient(
            &step,
            &labels,
            &labs,
            0,
            &regions[0],
            GradientOptions::from_settings(&settings())
        )
        .is_none());
    }

    #[test]
    fn a_low_contrast_step_edge_is_not_misread_as_a_gradient() {
        let step = image(96, 64, |x, _| {
            if x < 48 {
                [90, 90, 90, 255]
            } else {
                [104, 90, 90, 255]
            }
        });
        let (labels, regions, labs) = segment_regions(&step);
        assert_eq!(regions.len(), 1, "fixture exercises the edge guard");
        assert!(region_gradient(
            &step,
            &labels,
            &labs,
            0,
            &regions[0],
            GradientOptions::from_settings(&settings())
        )
        .is_none());
    }

    #[test]
    fn steep_diagonal_ramp_stays_a_single_gradient_region() {
        let ramp = image(64, 64, |x, y| {
            let amount = ((x + y) * 255 / 126) as u8;
            [amount, 24, 255 - amount, 255]
        });
        let (labels, regions, labs) = segment_regions(&ramp);
        assert_eq!(regions.len(), 1);
        let gradient = region_gradient(
            &ramp,
            &labels,
            &labs,
            0,
            &regions[0],
            GradientOptions::from_settings(&settings()),
        );
        assert!(matches!(
            gradient.map(|gradient| gradient.kind),
            Some(GradientKind::Linear { .. })
        ));
    }

    #[test]
    fn radial_glow_sample_detects_one_radial_region_before_quantization() {
        const SOURCE: &[u8] =
            include_bytes!("../../web/samples/gradients/orange-glow-gradient.jpg");
        let (source, _) = prepare_source(crate::decode(SOURCE).unwrap(), &settings()).unwrap();
        let (labels, regions, labs) = segment_regions(&source);
        assert_eq!(regions.len(), 1, "smooth glow should be one region");
        assert!(
            !has_crisp_internal_edge(&source, &labels, &labs, 0, &regions[0]),
            "JPEG glow should not be rejected as a crisp-edge region"
        );
        let region_samples: Vec<RegionSample> = regions[0]
            .pixels
            .iter()
            .map(|&index| RegionSample {
                x: (index % source.width) as f64,
                y: (index / source.width) as f64,
                color: [
                    source.data[index * 4],
                    source.data[index * 4 + 1],
                    source.data[index * 4 + 2],
                ],
            })
            .collect();
        assert!(
            detect_region(
                &region_samples,
                (
                    regions[0].bounds.0 as f64,
                    regions[0].bounds.1 as f64,
                    regions[0].bounds.2 as f64,
                    regions[0].bounds.3 as f64,
                ),
                GradientOptions::from_settings(&settings()),
            )
            .is_some(),
            "radial fit rejected the full smooth glow region"
        );
        assert!(matches!(
            region_gradient(
                &source,
                &labels,
                &labs,
                0,
                &regions[0],
                GradientOptions::from_settings(&settings()),
            )
            .map(|gradient| gradient.kind),
            Some(GradientKind::Radial { .. })
        ));
    }

    #[test]
    fn layered_output_keeps_two_independent_gradients_and_a_solid_object() {
        let source = image(160, 84, |x, y| {
            if (8..72).contains(&x) && (8..76).contains(&y) {
                if (26..42).contains(&x) && (28..48).contains(&y) {
                    [18, 18, 22, 255]
                } else {
                    let amount = ((x - 8) * 255 / 63) as u8;
                    [240, 40 + amount / 3, 30 + amount / 5, 255]
                }
            } else if (88..152).contains(&x) && (8..76).contains(&y) {
                let dx = x as f64 - 120.0;
                let dy = y as f64 - 42.0;
                let t = ((dx * dx + dy * dy).sqrt() / 42.0).clamp(0.0, 1.0);
                [20, (40.0 + 175.0 * t) as u8, (235.0 - 165.0 * t) as u8, 255]
            } else {
                [0, 0, 0, 0]
            }
        });
        let traced = vectorize(source, &settings()).unwrap();
        assert_eq!(traced.svg.matches("<linearGradient ").count(), 1);
        assert_eq!(traced.svg.matches("<radialGradient ").count(), 1);
        assert_eq!(traced.svg.matches("fill=\"url(#").count(), 2);
        assert!(traced.svg.contains("id=\"layered-object-"));
        assert!(traced.svg.contains("fill=\"#"));
    }

    #[test]
    fn flat_low_poly_faces_and_thin_lines_remain_solid_objects() {
        let source = image(96, 72, |x, y| {
            if y < 4 {
                [22, 22, 26, 255]
            } else if x < y {
                [220, 48, 40, 255]
            } else if x + y < 96 {
                [44, 150, 78, 255]
            } else {
                [48, 88, 210, 255]
            }
        });
        let traced = vectorize(source, &settings()).unwrap();
        assert!(!traced.svg.contains("Gradient "));
        assert!(!traced.svg.contains("fill=\"url(#"));
        assert!(
            traced.path_count >= 3,
            "flat faces and thin line stay editable"
        );
    }

    #[test]
    fn gently_noisy_gradient_stays_one_gradient_region() {
        let source = image(96, 64, |x, y| {
            let amount = (x * 255 / 95) as i16;
            let noise = ((x * 17 + y * 31) % 5) as i16 - 2;
            [
                (amount + noise).clamp(0, 255) as u8,
                (48 + noise).clamp(0, 255) as u8,
                (255 - amount + noise).clamp(0, 255) as u8,
                255,
            ]
        });
        let (labels, regions, labs) = segment_regions(&source);
        assert_eq!(regions.len(), 1);
        assert!(region_gradient(
            &source,
            &labels,
            &labs,
            0,
            &regions[0],
            GradientOptions::from_settings(&settings())
        )
        .is_some());
    }

    #[test]
    fn gradient_mode_off_keeps_every_region_solid() {
        let ramp = image(96, 64, |x, _| {
            let amount = (x * 255 / 95) as u8;
            [amount, 40, 255 - amount, 255]
        });
        let mut options = settings();
        options.gradient_mode = GradientMode::Off;
        let traced = vectorize(ramp, &options).unwrap();
        assert!(!traced.svg.contains("Gradient"));
        assert!(!traced.svg.contains("url(#"));
    }

    #[test]
    fn mesh_mode_falls_back_to_solid_palette_fills() {
        let ramp = image(96, 64, |x, _| {
            let amount = (x * 255 / 95) as u8;
            [amount, 40, 255 - amount, 255]
        });
        let mut options = settings();
        options.gradient_mode = GradientMode::Mesh;
        let traced = vectorize(ramp, &options).unwrap();
        assert!(!traced.svg.contains("Gradient"));
        assert!(!traced.svg.contains("fill=\"url(#"));
    }

    #[test]
    fn gradient_region_keeps_its_transparent_hole() {
        let source = image(96, 96, |x, y| {
            let dx = x as f64 - 48.0;
            let dy = y as f64 - 48.0;
            let radius = (dx * dx + dy * dy).sqrt();
            if (18.0..=40.0).contains(&radius) {
                let amount = ((radius - 18.0) / 22.0 * 255.0) as u8;
                [amount, 45, 255 - amount, 255]
            } else {
                [0, 0, 0, 0]
            }
        });
        let traced = vectorize(source, &settings()).unwrap();
        assert!(traced.svg.contains("<radialGradient "));
        let rendered = crate::raster::rasterize(&traced.svg, 1).unwrap();
        assert_eq!(rendered.data[(48 * rendered.width + 48) * 4 + 3], 0);
        assert!(
            rendered.data[(48 * rendered.width + 28) * 4 + 3] > 200,
            "ring point was not painted; path_count={}, svg={}",
            traced.path_count,
            traced.svg
        );
    }

    #[test]
    fn layered_color_output_is_byte_deterministic() {
        let source = image(72, 48, |x, _| {
            if x < 36 {
                let amount = (x * 255 / 35) as u8;
                [amount, 40, 255 - amount, 255]
            } else {
                [30, 180, 70, 255]
            }
        });
        let first = vectorize(source.clone(), &settings()).unwrap();
        let second = vectorize(source, &settings()).unwrap();
        assert_eq!(first.svg, second.svg);
    }
}
