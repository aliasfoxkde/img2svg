use crate::preprocess::RgbaImage;

/// Shape of a detected gradient, in SVG user space.
#[derive(Clone, Debug, PartialEq)]
pub enum GradientKind {
    Linear { x1: f64, y1: f64, x2: f64, y2: f64 },
    Radial { cx: f64, cy: f64, r: f64 },
}

/// A one-dimensional color ramp fitted to the image.
#[derive(Clone, Debug, PartialEq)]
pub struct Gradient {
    pub kind: GradientKind,
    pub stops: Vec<(f64, [u8; 3])>,
}

impl Gradient {
    pub fn to_svg(&self, width: u32, height: u32) -> String {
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

/// Fit the best linear or radial ramp. Returns `None` for photos, textures,
/// flat fills and anything that is not essentially one-dimensional.
pub fn detect(image: &RgbaImage) -> Option<Gradient> {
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

    let mut best_linear = (0.0, 0.0, 0.0, Vec::new());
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
    let min_score = if edge_fraction(image) < 0.01 {
        0.90
    } else {
        0.95
    };
    let kind = if best_radial.0 >= min_score && best_radial.0 > best_linear.0 + 0.02 {
        let (_, cx, cy, stops) = best_radial;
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
        let stops = sample_stops(&stops, 10);
        if spread(&stops) < 16 {
            return None;
        }
        Gradient {
            kind: GradientKind::Radial { cx, cy, r: radius },
            stops,
        }
    } else if best_linear.0 >= min_score {
        let (_, cos, sin, stops) = best_linear;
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
        let stops = sample_stops(&stops, 10);
        if spread(&stops) < 16 {
            return None;
        }
        Gradient {
            kind: GradientKind::Linear {
                x1: cos * min,
                y1: sin * min,
                x2: cos * max,
                y2: sin * max,
            },
            stops,
        }
    } else {
        return None;
    };
    Some(kind)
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
}
