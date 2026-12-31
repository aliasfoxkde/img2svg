use crate::preprocess::RgbaImage;
use crate::settings::{GradientMode, Settings};

/// User-controllable options for gradient detection and fitting.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GradientOptions {
    pub mode: GradientMode,
    pub stops: usize,
    pub angle_deg: Option<f64>,
    pub softness: u8,
    /// Edge-complexity tolerance (0 = strict smooth-only, 100 = keep gradients on busier images).
    pub complexity: u8,
}

impl GradientOptions {
    pub fn from_settings(settings: &Settings) -> Self {
        let clamped = settings.clamped();
        let stops = if clamped.gradient_stops == 0 {
            clamped.quantize_k as usize
        } else {
            clamped.gradient_stops as usize
        };
        let angle_deg = (clamped.gradient_angle >= 0).then_some(clamped.gradient_angle as f64);
        Self {
            mode: clamped.gradient_mode,
            stops: stops.clamp(2, 32),
            angle_deg,
            softness: clamped.gradient_softness,
            complexity: clamped.gradient_complexity,
        }
    }
}

/// A single smooth elliptical radial transition inside a 2D SVG gradient mesh.
#[derive(Clone, Debug, PartialEq)]
pub struct MeshBlob {
    pub cx: f64,
    pub cy: f64,
    pub rx: f64,
    pub ry: f64,
    pub angle_deg: f64,
    pub color: [u8; 3],
    pub opacity: f64,
}

/// Shape of a detected gradient, in SVG user space.
#[derive(Clone, Debug, PartialEq)]
pub enum GradientKind {
    Linear {
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
    },
    Radial {
        cx: f64,
        cy: f64,
        r: f64,
    },
    Mesh {
        cols: usize,
        rows: usize,
        /// Row-major `rows * cols` sampled RGB grid for piecewise-bilinear SVG bands.
        grid: Vec<[u8; 3]>,
        /// Extra softness/feathering factor (0.1–1.0).
        softness: f64,
    },
}

/// A one-dimensional color ramp fitted to the image.
#[derive(Clone, Debug, PartialEq)]
pub struct Gradient {
    pub kind: GradientKind,
    pub stops: Vec<(f64, [u8; 3])>,
}

impl Gradient {
    pub fn to_svg(&self, width: u32, height: u32) -> String {
        if let GradientKind::Mesh {
            cols,
            rows,
            grid,
            softness,
        } = &self.kind
        {
            let cols = (*cols).max(2);
            let rows = (*rows).max(2);
            let mut defs = String::new();
            let mut body = String::new();
            let row_h = height as f64 / (rows - 1) as f64;
            let feather = (softness.clamp(0.1, 1.0) * 0.12).clamp(0.0, 0.12);
            for r in 0..rows {
                let mut stops = String::new();
                for c in 0..cols {
                    let offset = c as f64 / (cols - 1) as f64;
                    let [red, green, blue] = grid[r * cols + c];
                    stops.push_str(&format!(
                        "<stop offset=\"{}\" stop-color=\"#{red:02x}{green:02x}{blue:02x}\"/>",
                        crate::svg::format_number(offset)
                    ));
                }
                defs.push_str(&format!(
                    "<linearGradient id=\"row-{r}\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"0\">{stops}</linearGradient>"
                ));
                if r == 0 {
                    body.push_str(&format!(
                        "<rect width=\"{width}\" height=\"{height}\" fill=\"url(#row-0)\"/>"
                    ));
                } else {
                    let y_top = (r - 1) as f64 * row_h;
                    let y_bot = r as f64 * row_h;
                    let pad = row_h * feather;
                    defs.push_str(&format!(
                        "<linearGradient id=\"fade-{r}\" gradientUnits=\"userSpaceOnUse\" x1=\"0\" y1=\"{y0}\" x2=\"0\" y2=\"{y1}\">\
<stop offset=\"0\" stop-color=\"#ffffff\" stop-opacity=\"0\"/>\
<stop offset=\"1\" stop-color=\"#ffffff\" stop-opacity=\"1\"/>\
</linearGradient>\
<mask id=\"mask-{r}\"><rect width=\"{width}\" height=\"{height}\" fill=\"url(#fade-{r})\"/></mask>",
                        y0 = crate::svg::format_number((y_top - pad).max(0.0)),
                        y1 = crate::svg::format_number((y_bot + pad).min(height as f64)),
                    ));
                    let rect_y = (y_top - pad).max(0.0);
                    let rect_h = (height as f64 - rect_y).max(1.0);
                    body.push_str(&format!(
                        "<rect y=\"{ry}\" width=\"{width}\" height=\"{rh}\" fill=\"url(#row-{r})\" mask=\"url(#mask-{r})\"/>",
                        ry = crate::svg::format_number(rect_y),
                        rh = crate::svg::format_number(rect_h),
                    ));
                }
            }
            return format!(
                "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\" viewBox=\"0 0 {width} {height}\">\
<defs>{defs}</defs>{body}</svg>"
            );
        }
        let stops: String = self
            .stops
            .iter()
            .map(|(offset, [red, green, blue])| {
                format!(
                    "<stop offset=\"{}\" stop-color=\"#{red:02x}{green:02x}{blue:02x}\"/>",
                    crate::svg::format_number(*offset)
                )
            })
            .collect();
        let (tag, attributes) = match &self.kind {
            GradientKind::Linear { x1, y1, x2, y2 } => (
                "linearGradient",
                format!(
                    "x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\"",
                    crate::svg::format_number(*x1),
                    crate::svg::format_number(*y1),
                    crate::svg::format_number(*x2),
                    crate::svg::format_number(*y2)
                ),
            ),
            GradientKind::Radial { cx, cy, r } => (
                "radialGradient",
                format!(
                    "cx=\"{}\" cy=\"{}\" r=\"{}\"",
                    crate::svg::format_number(*cx),
                    crate::svg::format_number(*cy),
                    crate::svg::format_number(*r)
                ),
            ),
            GradientKind::Mesh { .. } => unreachable!("mesh gradients return early above"),
        };
        format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\" viewBox=\"0 0 {width} {height}\">\
<defs><{tag} id=\"gradient\" gradientUnits=\"userSpaceOnUse\" {attributes}>{stops}</{tag}></defs>\
<rect width=\"{width}\" height=\"{height}\" fill=\"url(#gradient)\"/></svg>"
        )
    }
}

#[derive(Clone, Copy)]
struct Sample {
    x: f64,
    y: f64,
    color: [u8; 3],
}

/// A source pixel belonging to one pre-quantization connected region.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RegionSample {
    pub x: f64,
    pub y: f64,
    pub color: [u8; 3],
}

/// How much of the color variance is explained by binning pixels along one
/// coordinate. 1.0 is a perfect one-dimensional ramp.
fn score(
    samples: &[Sample],
    coordinate: impl Fn(&Sample) -> f64,
    bins: usize,
) -> Option<(f64, Vec<[u8; 3]>)> {
    let mut min = f64::INFINITY;
    let mut max = f64::NEG_INFINITY;
    for sample in samples {
        let value = coordinate(sample);
        min = min.min(value);
        max = max.max(value);
    }
    if max <= min {
        return None;
    }
    let mut buckets: Vec<Vec<&Sample>> = vec![Vec::new(); bins];
    for sample in samples {
        let index = (((coordinate(sample) - min) / (max - min)) * bins as f64) as usize;
        buckets[index.min(bins - 1)].push(sample);
    }
    let mut means = vec![[0.0f64; 3]; bins];
    let mut total = [0.0f64; 3];
    let mut count = 0usize;
    for (bucket, mean) in buckets.iter().zip(means.iter_mut()) {
        if bucket.is_empty() {
            continue;
        }
        for sample in bucket {
            for channel in 0..3 {
                mean[channel] += sample.color[channel] as f64;
            }
        }
        for channel in 0..3 {
            mean[channel] /= bucket.len() as f64;
            total[channel] += mean[channel] * bucket.len() as f64;
        }
        count += bucket.len();
    }
    for channel in total.iter_mut() {
        *channel /= count.max(1) as f64;
    }
    let mut between = 0.0;
    let mut within = 0.0;
    for (bucket, mean) in buckets.iter().zip(means.iter()) {
        for sample in bucket {
            for channel in 0..3 {
                between += (mean[channel] - total[channel]).powi(2);
                within += (sample.color[channel] as f64 - mean[channel]).powi(2);
            }
        }
    }
    let explained = between / (between + within).max(1e-9);
    let stops: Vec<[u8; 3]> = means
        .iter()
        .map(|mean| {
            [
                mean[0].round().clamp(0.0, 255.0) as u8,
                mean[1].round().clamp(0.0, 255.0) as u8,
                mean[2].round().clamp(0.0, 255.0) as u8,
            ]
        })
        .collect();
    Some((explained, stops))
}

fn sample_stops(stops: &[[u8; 3]], count: usize) -> Vec<(f64, [u8; 3])> {
    (0..count)
        .map(|index| {
            let offset = index as f64 / (count - 1).max(1) as f64;
            let source =
                ((offset * (stops.len() - 1) as f64).round() as usize).min(stops.len() - 1);
            (offset, stops[source])
        })
        .collect()
}

/// Share of adjacent pixel pairs with a strong color jump (global) AND the
/// peak fraction across an 8x8 tile grid so a small crisp shape/logo embedded
/// inside an otherwise smooth gradient is caught and preserved.
fn edge_stats(image: &RgbaImage) -> (f64, f64) {
    let (width, height) = (image.width, image.height);
    let data = &image.data;
    let mut edges = 0usize;
    let mut pairs = 0usize;
    let mut tile_edges = [0usize; 64];
    let mut tile_pairs = [0usize; 64];
    for y in (0..height).step_by(2) {
        let ty = ((y * 8) / height.max(1)).min(7);
        for x in (0..width.saturating_sub(2)).step_by(2) {
            let tx = ((x * 8) / width.max(1)).min(7);
            let tile = ty * 8 + tx;
            let a = (y * width + x) * 4;
            let b = (y * width + x + 2) * 4;
            let delta = (data[a] as i32 - data[b] as i32).abs()
                + (data[a + 1] as i32 - data[b + 1] as i32).abs()
                + (data[a + 2] as i32 - data[b + 2] as i32).abs();
            pairs += 1;
            tile_pairs[tile] += 1;
            if delta > 120 {
                edges += 1;
                tile_edges[tile] += 1;
            }
        }
    }
    let global = if pairs == 0 {
        0.0
    } else {
        edges as f64 / pairs as f64
    };
    let peak_tile = tile_edges
        .iter()
        .zip(tile_pairs.iter())
        .filter(|(_, &tp)| tp > 0)
        .map(|(&te, &tp)| te as f64 / tp as f64)
        .fold(0.0f64, f64::max);
    (global, peak_tile)
}

#[cfg(test)]
fn edge_fraction(image: &RgbaImage) -> f64 {
    edge_stats(image).0
}

fn spread(stops: &[(f64, [u8; 3])]) -> i32 {
    // The ends can match on a hue wheel (a rainbow starts and ends red), so
    // the range has to cover every stop, not just the first and last.
    (0..3)
        .map(|channel| {
            let mut min = 255i32;
            let mut max = 0i32;
            for stop in stops {
                min = min.min(stop.1[channel] as i32);
                max = max.max(stop.1[channel] as i32);
            }
            max - min
        })
        .max()
        .unwrap_or(0)
}

/// Fit the best linear, radial, or 2D mesh gradient using the default stop count.
pub fn detect(image: &RgbaImage) -> Option<Gradient> {
    detect_with_stops(image, 10)
}

/// Fit the best linear, radial, or 2D mesh gradient. `stop_count` tracks the
/// user's "Color layers" slider so transitions stay controllable.
pub fn detect_with_stops(image: &RgbaImage, stop_count: usize) -> Option<Gradient> {
    detect_with_options(
        image,
        GradientOptions {
            mode: GradientMode::Auto,
            stops: stop_count.clamp(2, 32),
            angle_deg: None,
            softness: 55,
            complexity: 0,
        },
    )
}

/// Build a piecewise-bilinear SVG gradient mesh using horizontal multi-stop
/// `<linearGradient>` rows blended vertically via `<mask>`. Exact for 4-corner
/// gradients (`cols=2, rows=2`) and scales smoothly to arbitrary swirls/auroras.
fn build_mesh(image: &RgbaImage, color_layers: usize, softness: u8) -> Option<Gradient> {
    let (width, height) = (image.width, image.height);
    let (cols, rows) = match color_layers {
        0..=4 => (2usize, 2usize),
        5..=8 => (4usize, 3usize),
        9..=16 => (6usize, 5usize),
        17..=24 => (8usize, 6usize),
        _ => (10usize, 8usize),
    };
    let mut grid = Vec::with_capacity(cols * rows);
    let mut stops = Vec::with_capacity(cols * rows);
    let sample_radius = (width.min(height) / (cols.max(rows) * 4)).max(1) as isize;
    for r in 0..rows {
        let cy = ((r as f64 / (rows - 1) as f64) * (height - 1) as f64).round() as isize;
        for c in 0..cols {
            let cx = ((c as f64 / (cols - 1) as f64) * (width - 1) as f64).round() as isize;
            let mut sum = [0u64; 3];
            let mut count = 0u64;
            let y0 = (cy - sample_radius).max(0) as usize;
            let y1 = (cy + sample_radius).min(height as isize - 1) as usize;
            let x0 = (cx - sample_radius).max(0) as usize;
            let x1 = (cx + sample_radius).min(width as isize - 1) as usize;
            let step = (sample_radius.unsigned_abs() / 3).max(1);
            for y in (y0..=y1).step_by(step) {
                for x in (x0..=x1).step_by(step) {
                    let o = (y * width + x) * 4;
                    sum[0] += image.data[o] as u64;
                    sum[1] += image.data[o + 1] as u64;
                    sum[2] += image.data[o + 2] as u64;
                    count += 1;
                }
            }
            let count = count.max(1);
            let color = [
                (sum[0] / count) as u8,
                (sum[1] / count) as u8,
                (sum[2] / count) as u8,
            ];
            grid.push(color);
            let idx = (r * cols + c) as f64 / ((cols * rows).saturating_sub(1).max(1)) as f64;
            stops.push((idx, color));
        }
    }
    if spread(&stops) < 16 {
        return None;
    }
    Some(Gradient {
        kind: GradientKind::Mesh {
            cols,
            rows,
            grid,
            softness: (softness.clamp(10, 100) as f64) / 100.0,
        },
        stops,
    })
}

/// Fit a gradient according to explicit user controls (`mode`, `stops`, `angle`, `softness`).
pub fn detect_with_options(image: &RgbaImage, options: GradientOptions) -> Option<Gradient> {
    if options.mode == GradientMode::Off {
        return None;
    }
    let stop_count = options.stops.clamp(2, 32);
    let (width, height) = (image.width, image.height);
    let pixels = width * height;
    if pixels < 100 {
        return None;
    }
    for pixel in image.data.as_chunks::<4>().0 {
        if pixel[3] < 250 {
            return None;
        }
    }
    let stride = (pixels / 20_000).max(1);
    let samples: Vec<Sample> = (0..pixels)
        .step_by(stride)
        .map(|index| {
            let offset = index * 4;
            Sample {
                x: (index % width) as f64,
                y: (index / width) as f64,
                color: [
                    image.data[offset],
                    image.data[offset + 1],
                    image.data[offset + 2],
                ],
            }
        })
        .collect();

    if options.mode == GradientMode::Mesh {
        return build_mesh(image, stop_count, options.softness);
    }

    let mut best_linear = (0.0, 0.0, 0.0, Vec::new());
    if let Some(deg) = options.angle_deg {
        let angle = deg.to_radians();
        let (sin, cos) = angle.sin_cos();
        if let Some((explained, stops)) =
            score(&samples, |sample| sample.x * cos + sample.y * sin, 16)
        {
            best_linear = (explained, cos, sin, stops);
        }
    } else {
        for step in 0..18 {
            let angle = step as f64 * std::f64::consts::PI / 18.0;
            let (sin, cos) = angle.sin_cos();
            if let Some((explained, stops)) =
                score(&samples, |sample| sample.x * cos + sample.y * sin, 16)
            {
                if explained > best_linear.0 {
                    best_linear = (explained, cos, sin, stops);
                }
            }
        }
    }

    let mut best_radial = (0.0, 0.0, 0.0, Vec::new());
    for grid_x in 1..=6 {
        for grid_y in 1..=6 {
            let cx = width as f64 * grid_x as f64 / 7.0;
            let cy = height as f64 * grid_y as f64 / 7.0;
            if let Some((explained, stops)) = score(
                &samples,
                |sample| ((sample.x - cx).powi(2) + (sample.y - cy).powi(2)).sqrt(),
                16,
            ) {
                if explained > best_radial.0 {
                    best_radial = (explained, cx, cy, stops);
                }
            }
        }
    }
    // Refine the center locally: the grid alone can be off by several pixels.
    for step in [
        width.max(height) as f64 / 14.0,
        width.max(height) as f64 / 56.0,
    ] {
        for dx in [-step, 0.0, step] {
            for dy in [-step, 0.0, step] {
                let cx = best_radial.1 + dx;
                let cy = best_radial.2 + dy;
                if let Some((explained, stops)) = score(
                    &samples,
                    |sample| ((sample.x - cx).powi(2) + (sample.y - cy).powi(2)).sqrt(),
                    16,
                ) {
                    if explained > best_radial.0 {
                        best_radial = (explained, cx, cy, stops);
                    }
                }
            }
        }
    }

    // A colorful illustration with smooth shading must not be flattened into
    // one ramp, so the bar is high. Images with no edges at all (true
    // gradients, glows) earn a lower bar: there is no structure to lose.
    let (edges, peak_tile_edges) = edge_stats(image);
    // Complexity tolerance (0..=100) raises both the global edge ceiling and the
    // 8x8 local tile ceiling (which protects small crisp shapes/logos inside a gradient).
    let complexity = options.complexity.min(100) as f64 / 100.0;
    let edge_limit = 0.015 + complexity * 0.125;
    let tile_edge_limit = 0.04 + complexity * 0.36;
    let smooth_enough = edges < edge_limit && peak_tile_edges < tile_edge_limit;
    let min_score = if smooth_enough {
        (0.90 - complexity * 0.12).max(0.75)
    } else {
        0.95
    };
    let build_radial = || -> Option<Gradient> {
        let (_, cx, cy, stops) = &best_radial;
        let radius = [
            (0.0 - cx).powi(2) + (0.0 - cy).powi(2),
            (width as f64 - cx).powi(2) + (0.0 - cy).powi(2),
            (0.0 - cx).powi(2) + (height as f64 - cy).powi(2),
            (width as f64 - cx).powi(2) + (height as f64 - cy).powi(2),
        ]
        .iter()
        .cloned()
        .fold(0.0f64, f64::max)
        .sqrt();
        let stops = sample_stops(stops, stop_count);
        if spread(&stops) < 16 {
            return None;
        }
        Some(Gradient {
            kind: GradientKind::Radial {
                cx: *cx,
                cy: *cy,
                r: radius,
            },
            stops,
        })
    };
    let build_linear = || -> Option<Gradient> {
        let (_, cos, sin, stops) = &best_linear;
        let corners = [
            (0.0, 0.0),
            (width as f64, 0.0),
            (0.0, height as f64),
            (width as f64, height as f64),
        ];
        let projections: Vec<f64> = corners.iter().map(|(x, y)| x * cos + y * sin).collect();
        let min = projections.iter().cloned().fold(f64::INFINITY, f64::min);
        let max = projections
            .iter()
            .cloned()
            .fold(f64::NEG_INFINITY, f64::max);
        let stops = sample_stops(stops, stop_count);
        if spread(&stops) < 16 {
            return None;
        }
        Some(Gradient {
            kind: GradientKind::Linear {
                x1: cos * min,
                y1: sin * min,
                x2: cos * max,
                y2: sin * max,
            },
            stops,
        })
    };
    let build_averaged = || -> Option<Gradient> {
        let (_, cos, sin, stops) = &best_linear;
        let corners = [
            (0.0, 0.0),
            (width as f64, 0.0),
            (0.0, height as f64),
            (width as f64, height as f64),
        ];
        let projections: Vec<f64> = corners.iter().map(|(x, y)| x * cos + y * sin).collect();
        let min = projections.iter().cloned().fold(f64::INFINITY, f64::min);
        let max = projections
            .iter()
            .cloned()
            .fold(f64::NEG_INFINITY, f64::max);
        // Smooth 2–3 stop averaged gradient (ignores spread gate so even subtle
        // photos/illustrations produce a clean stylized wash).
        let stop_n = stop_count.clamp(2, 3);
        let stops = sample_stops(stops, stop_n);
        Some(Gradient {
            kind: GradientKind::Linear {
                x1: cos * min,
                y1: sin * min,
                x2: cos * max,
                y2: sin * max,
            },
            stops,
        })
    };
    match options.mode {
        GradientMode::Off => None,
        GradientMode::Linear => build_linear(),
        GradientMode::Radial => build_radial(),
        GradientMode::Mesh => build_mesh(image, stop_count, options.softness),
        GradientMode::Averaged => build_averaged(),
        GradientMode::Auto => {
            if !smooth_enough && options.complexity < 100 {
                None
            } else if best_radial.0 >= min_score && best_radial.0 > best_linear.0 + 0.02 {
                build_radial()
            } else if best_linear.0 >= min_score {
                build_linear()
            } else if smooth_enough {
                build_mesh(image, stop_count, options.softness)
            } else {
                None
            }
        }
    }
}

/// Fit a gradient using only pixels assigned to one segmented region, so
/// colors from neighboring shapes cannot influence the fit.
pub(crate) fn detect_region(
    region_samples: &[RegionSample],
    bounds: (f64, f64, f64, f64),
    options: GradientOptions,
) -> Option<Gradient> {
    if matches!(options.mode, GradientMode::Off | GradientMode::Mesh) || region_samples.len() < 24 {
        return None;
    }
    let samples: Vec<Sample> = region_samples
        .iter()
        .map(|sample| Sample {
            x: sample.x,
            y: sample.y,
            color: sample.color,
        })
        .collect();
    let stop_count = if options.mode == GradientMode::Averaged {
        3
    } else {
        options.stops.clamp(2, 32)
    };
    let mut linear = (0.0, 0.0, 0.0, Vec::new());
    if options.mode != GradientMode::Radial {
        let start = options.angle_deg.map(f64::to_radians).unwrap_or(0.0);
        let steps = if options.angle_deg.is_some() { 1 } else { 18 };
        for index in 0..steps {
            let angle = start
                + (if options.angle_deg.is_some() {
                    std::f64::consts::PI
                } else {
                    std::f64::consts::PI
                }) * index as f64
                    / steps.max(1) as f64;
            let (sin, cos) = angle.sin_cos();
            if let Some((fit, stops)) = score(&samples, |s| s.x * cos + s.y * sin, 12) {
                if fit > linear.0 {
                    linear = (fit, cos, sin, stops);
                }
            }
        }
    }
    let (min_x, min_y, max_x, max_y) = bounds;
    let mut radial = (0.0, 0.0, 0.0, Vec::new());
    if options.mode != GradientMode::Linear {
        for gy in 1..=5 {
            for gx in 1..=5 {
                let cx = min_x + (max_x - min_x) * gx as f64 / 6.0;
                let cy = min_y + (max_y - min_y) * gy as f64 / 6.0;
                if let Some((fit, stops)) = score(
                    &samples,
                    |s| ((s.x - cx).powi(2) + (s.y - cy).powi(2)).sqrt(),
                    12,
                ) {
                    if fit > radial.0 {
                        radial = (fit, cx, cy, stops);
                    }
                }
            }
        }
    }
    let use_radial = match options.mode {
        GradientMode::Radial => true,
        GradientMode::Linear | GradientMode::Averaged => false,
        GradientMode::Auto => radial.0 >= linear.0 + 0.025,
        GradientMode::Off | GradientMode::Mesh => return None,
    };
    let (fit, kind, raw_stops) = if use_radial {
        let radius = samples
            .iter()
            .map(|s| ((s.x - radial.1).powi(2) + (s.y - radial.2).powi(2)).sqrt())
            .fold(0.0, f64::max);
        (
            radial.0,
            GradientKind::Radial {
                cx: radial.1,
                cy: radial.2,
                r: radius,
            },
            radial.3,
        )
    } else {
        let (cos, sin) = (linear.1, linear.2);
        let (min, max) = samples
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), s| {
                let p = s.x * cos + s.y * sin;
                (lo.min(p), hi.max(p))
            });
        (
            linear.0,
            GradientKind::Linear {
                x1: cos * min,
                y1: sin * min,
                x2: cos * max,
                y2: sin * max,
            },
            linear.3,
        )
    };
    if fit < (0.82 - options.complexity.min(100) as f64 * 0.0002).max(0.80) {
        return None;
    }
    let stops = sample_stops(&raw_stops, stop_count);
    (spread(&stops) >= 20).then_some(Gradient { kind, stops })
}

/// Fit per-shape `<linearGradient>` fills onto traced vector paths whose
/// underlying `source` pixels exhibit a smooth internal ramp, leaving flat
/// regions as plain solid fills.
pub fn apply_region_gradients(svg: &str, source: &RgbaImage) -> String {
    let mut defs = String::new();
    let mut body = String::with_capacity(svg.len());
    let mut rest = svg;
    let mut count = 0usize;
    let (w, h) = (source.width, source.height);

    while let Some(start) = rest.find("<path") {
        body.push_str(&rest[..start]);
        rest = &rest[start..];
        let end = rest.find('>').map(|at| at + 1).unwrap_or(rest.len());
        let tag = &rest[..end];
        rest = &rest[end..];

        let attrs = crate::svg::attributes(tag);
        let d = attrs
            .iter()
            .find(|(k, _)| *k == "d")
            .map(|(_, v)| *v)
            .unwrap_or("");
        let fill = attrs
            .iter()
            .find(|(k, _)| *k == "fill")
            .map(|(_, v)| *v)
            .unwrap_or("");
        if d.is_empty() || fill.is_empty() || fill.starts_with("url(") || fill == "none" {
            body.push_str(tag);
            continue;
        }
        let Some((min_x, min_y, max_x, max_y)) = path_bbox(d) else {
            body.push_str(tag);
            continue;
        };
        let x0 = (min_x.floor() as isize).clamp(0, w.saturating_sub(1) as isize) as usize;
        let y0 = (min_y.floor() as isize).clamp(0, h.saturating_sub(1) as isize) as usize;
        let x1 = (max_x.ceil() as isize).clamp(0, w.saturating_sub(1) as isize) as usize;
        let y1 = (max_y.ceil() as isize).clamp(0, h.saturating_sub(1) as isize) as usize;
        let bw = x1.saturating_sub(x0);
        let bh = y1.saturating_sub(y0);
        if bw < 12 || bh < 12 || bw * bh < 160 {
            body.push_str(tag);
            continue;
        }
        let step_x = (bw / 16).max(1);
        let step_y = (bh / 16).max(1);
        let mut samples = Vec::new();
        for y in (y0..=y1).step_by(step_y) {
            for x in (x0..=x1).step_by(step_x) {
                let offset = (y * w + x) * 4;
                if source.data[offset + 3] < 16 {
                    continue;
                }
                samples.push(Sample {
                    x: x as f64,
                    y: y as f64,
                    color: [
                        source.data[offset],
                        source.data[offset + 1],
                        source.data[offset + 2],
                    ],
                });
            }
        }
        if samples.len() < 16 {
            body.push_str(tag);
            continue;
        }
        let mut best: Option<(f64, f64, f64, Vec<[u8; 3]>)> = None;
        for deg in [0.0f64, 45.0, 90.0, 135.0] {
            let (sin, cos) = deg.to_radians().sin_cos();
            if let Some((explained, stops)) = score(&samples, |s| s.x * cos + s.y * sin, 6) {
                if best.as_ref().is_none_or(|b| explained > b.0) {
                    best = Some((explained, cos, sin, stops));
                }
            }
        }
        let Some((explained, cos, sin, raw_stops)) = best else {
            body.push_str(tag);
            continue;
        };
        let stops = sample_stops(&raw_stops, 3);
        if explained < 0.72 || spread(&stops) < 18 {
            body.push_str(tag);
            continue;
        }
        let corners = [
            (min_x, min_y),
            (max_x, min_y),
            (min_x, max_y),
            (max_x, max_y),
        ];
        let projections: Vec<f64> = corners.iter().map(|(x, y)| x * cos + y * sin).collect();
        let min_p = projections.iter().copied().fold(f64::INFINITY, f64::min);
        let max_p = projections
            .iter()
            .copied()
            .fold(f64::NEG_INFINITY, f64::max);
        let id = format!("sg-{count}");
        count += 1;
        let stop_xml: String = stops
            .iter()
            .map(|(off, [r, g, b])| {
                format!(
                    "<stop offset=\"{}\" stop-color=\"#{r:02x}{g:02x}{b:02x}\"/>",
                    crate::svg::format_number(*off)
                )
            })
            .collect();
        defs.push_str(&format!(
            "<linearGradient id=\"{id}\" gradientUnits=\"userSpaceOnUse\" x1=\"{x1}\" y1=\"{y1}\" x2=\"{x2}\" y2=\"{y2}\">{stop_xml}</linearGradient>",
            x1 = crate::svg::format_number(cos * min_p),
            y1 = crate::svg::format_number(sin * min_p),
            x2 = crate::svg::format_number(cos * max_p),
            y2 = crate::svg::format_number(sin * max_p),
        ));
        let updated = tag.replace(&format!("fill=\"{fill}\""), &format!("fill=\"url(#{id})\""));
        body.push_str(&updated);
    }
    body.push_str(rest);
    if defs.is_empty() {
        return body;
    }
    if let Some(svg_end) = body.find('>') {
        let mut out = String::with_capacity(body.len() + defs.len() + 16);
        out.push_str(&body[..=svg_end]);
        out.push_str("<defs>");
        out.push_str(&defs);
        out.push_str("</defs>");
        out.push_str(&body[svg_end + 1..]);
        out
    } else {
        body
    }
}

fn path_bbox(d: &str) -> Option<(f64, f64, f64, f64)> {
    let segs = crate::svg::parse_path(d).ok()?;
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    let mut push = |x: f64, y: f64| {
        min_x = min_x.min(x);
        min_y = min_y.min(y);
        max_x = max_x.max(x);
        max_y = max_y.max(y);
    };
    for seg in segs {
        match seg {
            crate::svg::Segment::Move { x, y } | crate::svg::Segment::Line { x, y } => push(x, y),
            crate::svg::Segment::Cubic {
                x1,
                y1,
                x2,
                y2,
                x,
                y,
            } => {
                push(x1, y1);
                push(x2, y2);
                push(x, y);
            }
            crate::svg::Segment::Close => {}
        }
    }
    if min_x.is_finite() && min_y.is_finite() {
        Some((min_x, min_y, max_x, max_y))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn accepts_a_ramp_whose_ends_match() {
        // A hue sweep: both ends are red, the middle is not.
        let colors = [[255, 0, 0], [0, 255, 0], [0, 0, 255], [255, 0, 0]];
        let stops: Vec<(f64, [u8; 3])> = colors
            .iter()
            .enumerate()
            .map(|(index, color)| (index as f64 / 3.0, *color))
            .collect();
        assert!(spread(&stops) >= 16);
    }

    #[test]
    fn edge_fraction_separates_ramps_from_edges() {
        assert_eq!(edge_fraction(&image(1, 8, |_, _| [1, 2, 3, 255])), 0.0);
        let flat = image(16, 16, |_, _| [120, 120, 120, 255]);
        assert!(detect(&flat).is_none());
        let tiny = image(2, 2, |x, y| [(x * 100) as u8, (y * 100) as u8, 0, 255]);
        assert!(detect(&tiny).is_none());
        let low_contrast = image(64, 8, |x, _| {
            let value = 100 + (x * 3 / 63) as u8;
            [value, value, value, 255]
        });
        assert!(detect(&low_contrast).is_none());
        let low_radial = image(32, 32, |x, y| {
            let distance = ((x as f64 - 16.0).hypot(y as f64 - 16.0) / 22.6 * 3.0) as u8;
            let value = 100 + distance;
            [value, value, value, 255]
        });
        assert!(detect(&low_radial).is_none());
        let ramp = image(32, 16, |x, _| {
            let value = (x * 8) as u8;
            [value, value, value, 255]
        });
        assert!(edge_fraction(&ramp) < 0.01);
        let checker = image(32, 16, |x, y| {
            let value = if (x / 4 + y / 4) % 2 == 0 { 0 } else { 255 };
            [value, value, value, 255]
        });
        assert!(edge_fraction(&checker) > 0.01);
    }

    #[test]
    fn detects_a_horizontal_ramp() {
        let img = image(64, 32, |x, _| {
            [(x * 255 / 63) as u8, 40, 255 - (x * 255 / 63) as u8, 255]
        });
        let gradient = detect(&img).expect("a smooth ramp");
        assert!(matches!(gradient.kind, GradientKind::Linear { .. }));
        assert_eq!(gradient.stops.len(), 10);
        assert!(gradient.to_svg(64, 32).contains("<linearGradient"));
    }

    #[test]
    fn detects_a_radial_glow() {
        let img = image(80, 80, |x, y| {
            let distance = ((x as f64 - 40.0).powi(2) + (y as f64 - 40.0).powi(2)).sqrt();
            let value = (255.0 - distance * 4.0).clamp(0.0, 255.0) as u8;
            [value, value / 2, 255 - value, 255]
        });
        let gradient = detect(&img).expect("a radial glow");
        assert!(matches!(gradient.kind, GradientKind::Radial { .. }));
        assert!(gradient.to_svg(80, 80).contains("<radialGradient"));
    }

    #[test]
    fn rejects_flat_and_noisy_images() {
        let flat = image(32, 32, |_, _| [10, 20, 30, 255]);
        assert!(detect(&flat).is_none());
        let mut seed = 12345u32;
        let noise = image(32, 32, |_, _| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            [
                (seed >> 24) as u8,
                (seed >> 16) as u8,
                (seed >> 8) as u8,
                255,
            ]
        });
        assert!(detect(&noise).is_none());
    }

    #[test]
    fn rejects_transparency() {
        let img = image(32, 32, |x, _| [x as u8, 0, 0, 128]);
        assert!(detect(&img).is_none());
    }

    #[test]
    fn detects_a_four_corner_mesh_gradient_and_respects_stop_count() {
        let img = image(64, 64, |x, y| {
            let u = x as f64 / 63.0;
            let v = y as f64 / 63.0;
            let r = ((1.0 - u) * (1.0 - v) * 90.0 + u * (1.0 - v) * 255.0 + u * v * 255.0) as u8;
            let g = ((1.0 - u) * v * 255.0 + u * v * 220.0) as u8;
            let b = ((1.0 - u) * (1.0 - v) * 255.0 + (1.0 - u) * v * 180.0) as u8;
            [r, g, b, 255]
        });
        let gradient = detect_with_stops(&img, 4).expect("4-corner mesh");
        assert!(matches!(gradient.kind, GradientKind::Mesh { .. }));
        let svg = gradient.to_svg(64, 64);
        assert!(svg.contains("<linearGradient"));
        assert!(svg.contains("<mask"));
        assert!(!svg.contains("<image"));

        let linear = image(64, 32, |x, _| {
            [(x * 255 / 63) as u8, 40, 255 - (x * 255 / 63) as u8, 255]
        });
        let g = detect_with_stops(&linear, 6).expect("6-stop linear");
        assert_eq!(g.stops.len(), 6);
    }

    #[test]
    fn respects_explicit_gradient_mode_and_angle() {
        let img = image(64, 32, |x, _| {
            [(x * 255 / 63) as u8, 40, 255 - (x * 255 / 63) as u8, 255]
        });
        assert!(detect_with_options(
            &img,
            GradientOptions {
                mode: GradientMode::Off,
                stops: 8,
                angle_deg: None,
                softness: 55,
                complexity: 0,
            }
        )
        .is_none());

        let forced_linear = detect_with_options(
            &img,
            GradientOptions {
                mode: GradientMode::Linear,
                stops: 5,
                angle_deg: Some(0.0),
                softness: 55,
                complexity: 0,
            },
        )
        .expect("forced linear");
        assert!(matches!(forced_linear.kind, GradientKind::Linear { .. }));
        assert_eq!(forced_linear.stops.len(), 5);

        let forced_mesh = detect_with_options(
            &img,
            GradientOptions {
                mode: GradientMode::Mesh,
                stops: 8,
                angle_deg: None,
                softness: 80,
                complexity: 0,
            },
        )
        .expect("forced mesh");
        assert!(matches!(forced_mesh.kind, GradientKind::Mesh { .. }));

        let averaged = detect_with_options(
            &img,
            GradientOptions {
                mode: GradientMode::Averaged,
                stops: 8,
                angle_deg: Some(0.0),
                softness: 55,
                complexity: 0,
            },
        )
        .expect("averaged gradient");
        assert!(matches!(averaged.kind, GradientKind::Linear { .. }));
        assert_eq!(averaged.stops.len(), 3);
    }

    #[test]
    fn fits_per_shape_gradients_only_on_shaded_regions() {
        let img = image(64, 32, |x, _| {
            if x < 32 {
                // Smooth shaded left half
                let v = (x * 255 / 31) as u8;
                [v, 40, 255 - v, 255]
            } else {
                // Flat right half
                [20, 200, 20, 255]
            }
        });
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="32" viewBox="0 0 64 32"><path d="M0 0 L32 0 L32 32 L0 32 Z" fill="#802880"/><path d="M32 0 L64 0 L64 32 L32 32 Z" fill="#14c814"/></svg>"##;
        let out = apply_region_gradients(svg, &img);
        assert!(out.contains("<linearGradient id=\"sg-0\""));
        assert!(out.contains("fill=\"url(#sg-0)\""));
        assert!(out.contains("fill=\"#14c814\""));
    }

    #[test]
    fn local_edge_guard_protects_small_shape_inside_smooth_gradient() {
        let img = image(128, 128, |x, y| {
            // Small crisp dark box covering ~3% of a smooth gradient canvas.
            if (52..76).contains(&x) && (52..76).contains(&y) {
                [10, 10, 10, 255]
            } else {
                let v = (x * 255 / 127) as u8;
                [v, 180, 255 - v, 255]
            }
        });
        let (global, peak_tile) = edge_stats(&img);
        assert!(global < 0.015, "global edge fraction was {global}");
        assert!(peak_tile > 0.04, "peak tile edge fraction was {peak_tile}");
        assert!(
            detect(&img).is_none(),
            "small embedded shape should prevent whole-image gradient collapse"
        );
    }

    #[test]
    fn options_from_settings_and_score_edge_cases() {
        let settings = Settings::default();
        let options = GradientOptions::from_settings(&settings);
        assert!(options.stops >= 2);
        let samples: Vec<Sample> = (0..64)
            .map(|i| {
                let v = (i % 8) as u8;
                Sample {
                    x: (i % 8) as f64,
                    y: (i / 8) as f64,
                    color: [v, v, v],
                }
            })
            .collect();
        let (explained, stops) = score(&samples, |s| s.x + s.y, 4).expect("ramp scores");
        assert!(explained > 0.0);
        assert!(!stops.is_empty());
    }

    #[test]
    fn forced_radial_and_auto_modes() {
        let img = image(80, 80, |x, y| {
            let distance = ((x as f64 - 40.0).powi(2) + (y as f64 - 40.0).powi(2)).sqrt();
            let value = (255.0 - distance * 4.0).clamp(0.0, 255.0) as u8;
            [value, value / 2, 255 - value, 255]
        });
        let radial = detect_with_options(
            &img,
            GradientOptions {
                mode: GradientMode::Radial,
                stops: 6,
                angle_deg: None,
                softness: 55,
                complexity: 0,
            },
        );
        assert!(radial.is_some());
        let auto = detect_with_options(
            &img,
            GradientOptions {
                mode: GradientMode::Auto,
                stops: 6,
                angle_deg: None,
                softness: 55,
                complexity: 0,
            },
        );
        assert!(auto.is_some());
    }

    #[test]
    fn region_gradients_skip_unusable_and_tiny_paths() {
        let img = image(64, 32, |x, _| {
            let v = (x * 255 / 31) as u8;
            [v, 40, 255 - v, 255]
        });
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="32" viewBox="0 0 64 32"><path d="M0 0 L4 0 L4 4 Z" fill="#802880"/><path d="M0 0" fill="none"/><path d="M0 0" fill="url(#x)"/></svg>"##;
        let out = apply_region_gradients(svg, &img);
        assert!(!out.contains("<defs>"));
        assert!(out.contains("fill=\"none\""));
    }

    #[test]
    fn path_bbox_returns_none_for_empty_path() {
        assert!(path_bbox("").is_none());
        assert!(path_bbox("M0 0 L10 10").is_some());
    }
}
