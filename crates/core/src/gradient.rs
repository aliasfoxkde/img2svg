use crate::preprocess::RgbaImage;

/// A linear gradient fitted to the whole image, in SVG user space.
#[derive(Clone, Debug, PartialEq)]
pub struct LinearGradient {
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
    pub stops: Vec<(f64, [u8; 3])>,
}

impl LinearGradient {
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
        format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\" viewBox=\"0 0 {width} {height}\">\
<defs><linearGradient id=\"gradient\" gradientUnits=\"userSpaceOnUse\" x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\">{stops}</linearGradient></defs>\
<rect width=\"{width}\" height=\"{height}\" fill=\"url(#gradient)\"/></svg>",
            crate::svg::format_number(self.x1),
            crate::svg::format_number(self.y1),
            crate::svg::format_number(self.x2),
            crate::svg::format_number(self.y2)
        )
    }
}

fn solve3(matrix: [[f64; 3]; 3], rhs: [f64; 3]) -> Option<[f64; 3]> {
    let det = |m: [[f64; 3]; 3]| {
        m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
            - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
    };
    let base = det(matrix);
    if base.abs() < 1e-9 {
        return None;
    }
    let mut out = [0.0; 3];
    for column in 0..3 {
        let mut replaced = matrix;
        for row in 0..3 {
            replaced[row][column] = rhs[row];
        }
        out[column] = det(replaced) / base;
    }
    Some(out)
}

/// Fit a single linear gradient across the image. Returns `None` when the
/// image is not explained by one smooth ramp (photos, flat fills, textures).
pub fn detect(image: &RgbaImage) -> Option<LinearGradient> {
    let (width, height) = (image.width, image.height);
    let count = width * height;
    if count < 100 {
        return None;
    }
    for pixel in image.data.chunks_exact(4) {
        if pixel[3] < 250 {
            return None;
        }
    }

    // Basis sums for the least-squares plane c = a + bx*x + by*y per channel.
    let mut basis = [[0.0f64; 3]; 3];
    let mut sums = [[0.0f64; 3]; 3];
    for y in 0..height {
        for x in 0..width {
            let offset = (y * width + x) * 4;
            let row = [1.0, x as f64, y as f64];
            for i in 0..3 {
                for j in 0..3 {
                    basis[i][j] += row[i] * row[j];
                }
                for channel in 0..3 {
                    sums[channel][i] += row[i] * image.data[offset + channel] as f64;
                }
            }
        }
    }
    let mut planes = [[0.0f64; 3]; 3];
    for channel in 0..3 {
        planes[channel] = solve3(basis, sums[channel])?;
    }

    // Goodness of fit and color spread.
    let mut residual = 0.0f64;
    let mut mean = [0.0f64; 3];
    for pixel in image.data.chunks_exact(4) {
        for channel in 0..3 {
            mean[channel] += pixel[channel] as f64;
        }
    }
    for value in mean.iter_mut() {
        *value /= count as f64;
    }
    let mut variance = 0.0f64;
    for pixel in image.data.chunks_exact(4) {
        for channel in 0..3 {
            variance += (pixel[channel] as f64 - mean[channel]).powi(2);
        }
    }
    for y in 0..height {
        for x in 0..width {
            let offset = (y * width + x) * 4;
            for channel in 0..3 {
                let predicted =
                    planes[channel][0] + planes[channel][1] * x as f64 + planes[channel][2] * y as f64;
                residual += (image.data[offset + channel] as f64 - predicted).powi(2);
            }
        }
    }
    let rms = (residual / (3.0 * count as f64)).sqrt();
    if rms > 3.0 || variance <= 0.0 {
        return None;
    }
    if 1.0 - residual / variance < 0.985 {
        return None;
    }

    // Direction of the strongest color change. Averaging the per-channel
    // gradients can cancel out (red rising while blue falls), so keep the
    // channel with the largest spatial derivative.
    let mut direction = [0.0f64, 0.0f64];
    let mut length = 0.0f64;
    for plane in &planes {
        let candidate = (plane[1] * plane[1] + plane[2] * plane[2]).sqrt();
        if candidate > length {
            length = candidate;
            direction = [plane[1], plane[2]];
        }
    }
    if length < 1e-6 {
        return None;
    }
    direction[0] /= length;
    direction[1] /= length;

    // Project the image corners onto the direction.
    let corners = [
        (0.0, 0.0),
        (width as f64, 0.0),
        (0.0, height as f64),
        (width as f64, height as f64),
    ];
    let mut min = f64::INFINITY;
    let mut max = f64::NEG_INFINITY;
    for (x, y) in corners {
        let projection = x * direction[0] + y * direction[1];
        min = min.min(projection);
        max = max.max(projection);
    }
    if max - min < 1.0 {
        return None;
    }

    let color_at = |projection: f64| -> [u8; 3] {
        let x = projection * direction[0];
        let y = projection * direction[1];
        let mut color = [0u8; 3];
        for (channel, plane) in planes.iter().enumerate() {
            let value = plane[0] + plane[1] * x + plane[2] * y;
            color[channel] = value.round().clamp(0.0, 255.0) as u8;
        }
        color
    };
    let first = color_at(min);
    let last = color_at(max);
    let spread = (0..3)
        .map(|channel| (first[channel] as i32 - last[channel] as i32).abs())
        .max()
        .unwrap_or(0);
    if spread < 16 {
        return None;
    }

    let stops = (0..=4)
        .map(|step| {
            let offset = step as f64 / 4.0;
            (offset, color_at(min + (max - min) * offset))
        })
        .collect();
    Some(LinearGradient {
        x1: direction[0] * min,
        y1: direction[1] * min,
        x2: direction[0] * max,
        y2: direction[1] * max,
        stops,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(width: usize, height: usize, mut pixel: impl FnMut(usize, usize) -> [u8; 4]) -> RgbaImage {
        let mut data = Vec::with_capacity(width * height * 4);
        for y in 0..height {
            for x in 0..width {
                data.extend_from_slice(&pixel(x, y));
            }
        }
        RgbaImage::new(width, height, data).unwrap()
    }

    #[test]
    fn detects_a_horizontal_ramp() {
        let img = image(64, 32, |x, _| {
            let value = (x * 255 / 63) as u8;
            [value, 40, 255 - value, 255]
        });
        let gradient = detect(&img).expect("a smooth ramp");
        assert!(gradient.x2 > gradient.x1);
        assert_eq!(gradient.stops.len(), 5);
        assert!(gradient.to_svg(64, 32).contains("<linearGradient"));
    }

    #[test]
    fn rejects_flat_and_noisy_images() {
        let flat = image(32, 32, |_, _| [10, 20, 30, 255]);
        assert!(detect(&flat).is_none());
        let mut seed = 12345u32;
        let noise = image(32, 32, |_, _| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            [(seed >> 24) as u8, (seed >> 16) as u8, (seed >> 8) as u8, 255]
        });
        assert!(detect(&noise).is_none());
    }

    #[test]
    fn rejects_transparency() {
        let img = image(32, 32, |x, _| [x as u8, 0, 0, 128]);
        assert!(detect(&img).is_none());
    }
}
