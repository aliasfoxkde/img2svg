use crate::preprocess::RgbaImage;
use crate::settings::{GradientMode, Settings};

/// User-controllable options for gradient detection and fitting.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GradientOptions {
    pub mode: GradientMode,
    pub stops: usize,
    pub angle_deg: Option<f64>,
    pub softness: u8,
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
    Linear { x1: f64, y1: f64, x2: f64, y2: f64 },
    Radial { cx: f64, cy: f64, r: f64 },
    Mesh { base: [u8; 3], blobs: Vec<MeshBlob> },
}

/// A one-dimensional color ramp fitted to the image.
#[derive(Clone, Debug, PartialEq)]
pub struct Gradient {
    pub kind: GradientKind,
    pub stops: Vec<(f64, [u8; 3])>,
}

impl Gradient {
    pub fn to_svg(&self, width: u32, height: u32) -> String {
        if let GradientKind::Mesh { base, blobs } = &self.kind {
            let mut defs = String::new();
            let mut rects = format!(
                "<rect width=\"{width}\" height=\"{height}\" fill=\"#{:02x}{:02x}{:02x}\"/>",
                base[0], base[1], base[2]
            );
            for (index, blob) in blobs.iter().enumerate() {
                let id = format!("mesh-{index}");
                let [r, g, b] = blob.color;
                defs.push_str(&format!(
                    "<radialGradient id=\"{id}\" gradientUnits=\"userSpaceOnUse\" cx=\"0\" cy=\"0\" r=\"1\" \
gradientTransform=\"translate({cx} {cy}) rotate({ang}) scale({rx} {ry})\">\
<stop offset=\"0\" stop-color=\"#{r:02x}{g:02x}{b:02x}\" stop-opacity=\"{op}\"/>\
<stop offset=\"0.52\" stop-color=\"#{r:02x}{g:02x}{b:02x}\" stop-opacity=\"{mid}\"/>\
<stop offset=\"1\" stop-color=\"#{r:02x}{g:02x}{b:02x}\" stop-opacity=\"0\"/>\
</radialGradient>",
                    cx = crate::svg::format_number(blob.cx),
                    cy = crate::svg::format_number(blob.cy),
                    ang = crate::svg::format_number(blob.angle_deg),
                    rx = crate::svg::format_number(blob.rx.max(1.0)),
                    ry = crate::svg::format_number(blob.ry.max(1.0)),
                    op = crate::svg::format_number(blob.opacity),
                    mid = crate::svg::format_number(blob.opacity * 0.48),
                ));
                rects.push_str(&format!(
                    "<rect width=\"{width}\" height=\"{height}\" fill=\"url(#{id})\"/>"
                ));
            }
            return format!(
                "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\" viewBox=\"0 0 {width} {height}\">\
<defs>{defs}</defs>{rects}</svg>"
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

/// Share of adjacent pixel pairs with a strong color jump. True gradients and
/// glows score near zero; illustrations and photos have edges.
fn edge_fraction(image: &RgbaImage) -> f64 {
    let (width, height) = (image.width, image.height);
    let data = &image.data;
    let mut edges = 0usize;
    let mut pairs = 0usize;
    for y in (0..height).step_by(2) {
        for x in (0..width.saturating_sub(2)).step_by(2) {
            let a = (y * width + x) * 4;
            let b = (y * width + x + 2) * 4;
            let delta = (data[a] as i32 - data[b] as i32).abs()
                + (data[a + 1] as i32 - data[b + 1] as i32).abs()
                + (data[a + 2] as i32 - data[b + 2] as i32).abs();
            pairs += 1;
            if delta > 120 {
                edges += 1;
            }
        }
    }
    if pairs == 0 {
        0.0
    } else {
        edges as f64 / pairs as f64
    }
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
        },
    )
}

/// Compute the average border color to anchor the base `<rect>` of a mesh.
fn border_average(image: &RgbaImage) -> [u8; 3] {
    let (width, height) = (image.width, image.height);
    let mut sum = [0u64; 3];
    let mut count = 0u64;
    let mut add = |x: usize, y: usize| {
        let offset = (y * width + x) * 4;
        sum[0] += image.data[offset] as u64;
        sum[1] += image.data[offset + 1] as u64;
        sum[2] += image.data[offset + 2] as u64;
        count += 1;
    };
    for x in 0..width {
        add(x, 0);
        add(x, height - 1);
    }
    for y in 1..height.saturating_sub(1) {
        add(0, y);
        add(width - 1, y);
    }
    let count = count.max(1);
    [
        (sum[0] / count) as u8,
        (sum[1] / count) as u8,
        (sum[2] / count) as u8,
    ]
}

/// Build an adaptive 2D mesh using oriented elliptical `<radialGradient>` lobes
/// clustered in 5D `(x, y, r, g, b)` space so curved/swirling gradients keep
/// vivid colors and sharp lobe orientation instead of muddying on a rigid grid.
fn build_mesh(image: &RgbaImage, color_layers: usize, softness: u8) -> Option<Gradient> {
    let (width, height) = (image.width, image.height);
    let (wf, hf) = (width as f64, height as f64);
    let base = border_average(image);
    let k = color_layers.clamp(4, 28);

    // Subsample to ~2,400 points so 5D k-means stays instant in WASM.
    let total = width * height;
    let stride = (total / 2_400).max(1);
    let mut pts: Vec<[f64; 5]> = Vec::with_capacity(2_500);
    for index in (0..total).step_by(stride) {
        let x = (index % width) as f64;
        let y = (index / width) as f64;
        let offset = index * 4;
        let (r, g, b) = (
            image.data[offset] as f64,
            image.data[offset + 1] as f64,
            image.data[offset + 2] as f64,
        );
        // Slightly emphasize spatial locality so distinct lobes stay compact.
        pts.push([
            x / wf.max(1.0) * 1.15,
            y / hf.max(1.0) * 1.15,
            r / 255.0,
            g / 255.0,
            b / 255.0,
        ]);
    }
    if pts.len() < k {
        return None;
    }

    // Farthest-point seeding weighted by distance from border color so vivid
    // swirl lobes (orange, magenta, purple, cyan) always get dedicated blobs.
    let base_pt = [
        base[0] as f64 / 255.0,
        base[1] as f64 / 255.0,
        base[2] as f64 / 255.0,
    ];
    let dist5 =
        |a: &[f64; 5], b: &[f64; 5]| -> f64 { (0..5).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>() };
    let first = pts
        .iter()
        .enumerate()
        .max_by(|(_, a), (_, b)| {
            let da = (a[2] - base_pt[0]).powi(2)
                + (a[3] - base_pt[1]).powi(2)
                + (a[4] - base_pt[2]).powi(2);
            let db = (b[2] - base_pt[0]).powi(2)
                + (b[3] - base_pt[1]).powi(2)
                + (b[4] - base_pt[2]).powi(2);
            da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|(i, _)| i)
        .unwrap_or(0);
    let mut centers: Vec<[f64; 5]> = vec![pts[first]];
    let mut nearest: Vec<f64> = pts.iter().map(|p| dist5(p, &centers[0])).collect();
    while centers.len() < k {
        let mut best_i = 0usize;
        let mut best_score = -1.0f64;
        for (i, d) in nearest.iter().enumerate() {
            if *d > best_score {
                best_score = *d;
                best_i = i;
            }
        }
        if best_score <= 1e-6 {
            break;
        }
        let c = pts[best_i];
        centers.push(c);
        for (i, p) in pts.iter().enumerate() {
            nearest[i] = nearest[i].min(dist5(p, &c));
        }
    }

    // 6 Lloyd iterations settle each center on its true lobe centroid.
    let mut assign = vec![0usize; pts.len()];
    for _ in 0..6 {
        let mut sums = vec![[0.0f64; 5]; centers.len()];
        let mut counts = vec![0usize; centers.len()];
        for (idx, p) in pts.iter().enumerate() {
            let mut best = 0usize;
            let mut best_d = f64::INFINITY;
            for (ci, c) in centers.iter().enumerate() {
                let d = dist5(p, c);
                if d < best_d {
                    best_d = d;
                    best = ci;
                }
            }
            assign[idx] = best;
            for ch in 0..5 {
                sums[best][ch] += p[ch];
            }
            counts[best] += 1;
        }
        for (ci, c) in centers.iter_mut().enumerate() {
            if counts[ci] > 0 {
                let inv = 1.0 / counts[ci] as f64;
                for ch in 0..5 {
                    c[ch] = sums[ci][ch] * inv;
                }
            }
        }
    }

    // Fit an oriented ellipse to each cluster via 2x2 spatial covariance.
    let softness_factor = (softness.clamp(10, 100) as f64) / 55.0;
    let radius_scale = 1.45 + 0.85 * softness_factor;
    let opacity = (0.86 + 0.12 * softness_factor).clamp(0.75, 0.99);
    let mut blobs: Vec<MeshBlob> = Vec::with_capacity(centers.len());
    for (ci, center) in centers.iter().enumerate() {
        let mut xs = 0.0f64;
        let mut ys = 0.0f64;
        let mut n = 0usize;
        for (idx, p) in pts.iter().enumerate() {
            if assign[idx] == ci {
                xs += p[0] / 1.15 * wf;
                ys += p[1] / 1.15 * hf;
                n += 1;
            }
        }
        if n == 0 {
            continue;
        }
        let cx = xs / n as f64;
        let cy = ys / n as f64;
        let mut cxx = 0.0f64;
        let mut cyy = 0.0f64;
        let mut cxy = 0.0f64;
        for (idx, p) in pts.iter().enumerate() {
            if assign[idx] == ci {
                let dx = p[0] / 1.15 * wf - cx;
                let dy = p[1] / 1.15 * hf - cy;
                cxx += dx * dx;
                cyy += dy * dy;
                cxy += dx * dy;
            }
        }
        let inv = 1.0 / n as f64;
        cxx *= inv;
        cyy *= inv;
        cxy *= inv;
        let trace = cxx + cyy;
        let disc = ((cxx - cyy).powi(2) + 4.0 * cxy * cxy).sqrt();
        let eig1 = ((trace + disc) * 0.5).max(16.0);
        let eig2 = ((trace - disc) * 0.5).max(16.0);
        let angle_deg = if cxy.abs() > 1e-6 {
            0.5 * (2.0 * cxy).atan2(cxx - cyy).to_degrees()
        } else if cyy > cxx {
            90.0
        } else {
            0.0
        };
        let color = [
            (center[2] * 255.0).round().clamp(0.0, 255.0) as u8,
            (center[3] * 255.0).round().clamp(0.0, 255.0) as u8,
            (center[4] * 255.0).round().clamp(0.0, 255.0) as u8,
        ];
        // Skip blobs nearly identical to the base border color to keep the SVG lean.
        let base_dist = (color[0] as i32 - base[0] as i32).abs()
            + (color[1] as i32 - base[1] as i32).abs()
            + (color[2] as i32 - base[2] as i32).abs();
        if base_dist < 18 && centers.len() > 2 {
            continue;
        }
        blobs.push(MeshBlob {
            cx,
            cy,
            rx: eig1.sqrt() * radius_scale,
            ry: eig2.sqrt() * radius_scale,
            angle_deg,
            color,
            opacity,
        });
    }
    if blobs.is_empty() {
        return None;
    }
    // Draw broad washes first, tighter vivid cores on top.
    blobs.sort_by(|a, b| {
        (b.rx * b.ry)
            .partial_cmp(&(a.rx * a.ry))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let total_blobs = blobs.len();
    let stops: Vec<(f64, [u8; 3])> = blobs
        .iter()
        .enumerate()
        .map(|(i, b)| {
            (
                i as f64 / total_blobs.saturating_sub(1).max(1) as f64,
                b.color,
            )
        })
        .collect();
    if spread(&stops) < 16 {
        return None;
    }
    Some(Gradient {
        kind: GradientKind::Mesh { base, blobs },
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
    let edges = edge_fraction(image);
    let min_score = if edges < 0.015 { 0.90 } else { 0.95 };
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
    match options.mode {
        GradientMode::Off => None,
        GradientMode::Linear => build_linear(),
        GradientMode::Radial => build_radial(),
        GradientMode::Mesh => build_mesh(image, stop_count, options.softness),
        GradientMode::Auto => {
            if best_radial.0 >= min_score && best_radial.0 > best_linear.0 + 0.02 {
                build_radial()
            } else if best_linear.0 >= min_score {
                build_linear()
            } else if edges < 0.015 {
                build_mesh(image, stop_count, options.softness)
            } else {
                None
            }
        }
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
        assert!(svg.contains("<radialGradient"));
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
            },
        )
        .expect("forced mesh");
        assert!(matches!(forced_mesh.kind, GradientKind::Mesh { .. }));
    }
}
