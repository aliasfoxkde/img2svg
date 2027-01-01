use crate::error::{Error, Result};
use crate::gradient::{detect_with_options, Gradient, GradientOptions};
use crate::settings::{PaletteMode, Quantizer, Settings};

/// Plain RGBA8 image; the only pixel container the core needs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RgbaImage {
    pub width: usize,
    pub height: usize,
    pub data: Vec<u8>,
}

impl RgbaImage {
    pub fn new(width: usize, height: usize, data: Vec<u8>) -> Result<Self> {
        let Some(pixels) = width.checked_mul(height) else {
            return Err(Error::InvalidDimensions);
        };
        let Some(byte_len) = pixels.checked_mul(4) else {
            return Err(Error::InvalidDimensions);
        };
        if width == 0
            || height == 0
            || width > u32::MAX as usize
            || height > u32::MAX as usize
            || data.len() != byte_len
        {
            return Err(Error::InvalidDimensions);
        }
        Ok(Self {
            width,
            height,
            data,
        })
    }

    pub fn to_buffer(&self) -> image::RgbaImage {
        image::RgbaImage::from_raw(self.width as u32, self.height as u32, self.data.clone())
            .expect("dimensions were validated on construction")
    }

    pub fn from_buffer(buffer: image::RgbaImage) -> Self {
        Self {
            width: buffer.width() as usize,
            height: buffer.height() as usize,
            data: buffer.into_raw(),
        }
    }
}

pub struct Prepared {
    pub image: RgbaImage,
    pub palette: Vec<[u8; 3]>,
    pub background: Option<[u8; 3]>,
    /// Set when the whole image is explained by one smooth color ramp.
    pub gradient: Option<Gradient>,
}

fn grayscale(image: &mut RgbaImage) {
    for pixel in image.data.as_chunks_mut::<4>().0 {
        let gray = (pixel[0] as f32 * 0.299 + pixel[1] as f32 * 0.587 + pixel[2] as f32 * 0.114)
            .round() as u8;
        pixel[0] = gray;
        pixel[1] = gray;
        pixel[2] = gray;
    }
}

fn blur(image: &mut RgbaImage, sigma: f32) {
    if sigma <= 0.0 {
        return;
    }
    let buffer = image::imageops::blur(&image.to_buffer(), sigma);
    *image = RgbaImage::from_buffer(buffer);
}

/// Contrast, brightness, optional invert and threshold applied before tracing.
fn adjust_input(image: &mut RgbaImage, settings: &Settings) {
    let contrast = settings.pre_contrast as f32;
    let brightness = settings.pre_brightness as f32;
    let threshold = settings.pre_threshold;
    let invert = settings.invert;
    if contrast == 0.0 && brightness == 0.0 && threshold == 0 && !invert {
        return;
    }
    let factor = (259.0 * (contrast + 255.0)) / (255.0 * (259.0 - contrast));
    for pixel in image.data.as_chunks_mut::<4>().0 {
        if pixel[3] == 0 {
            continue;
        }
        let mut channels = [0f32; 3];
        for channel in 0..3 {
            let base = if invert {
                255.0 - pixel[channel] as f32
            } else {
                pixel[channel] as f32
            };
            let value = base + brightness;
            channels[channel] = (factor * (value - 128.0) + 128.0).clamp(0.0, 255.0);
        }
        if threshold > 0 {
            let luminance = 0.2126 * channels[0] + 0.7152 * channels[1] + 0.0722 * channels[2];
            let value = if luminance >= threshold as f32 {
                255.0
            } else {
                0.0
            };
            channels = [value; 3];
        }
        for channel in 0..3 {
            pixel[channel] = channels[channel] as u8;
        }
    }
}

fn resize(image: &mut RgbaImage, resolution: u32) {
    let longest = image.width.max(image.height);
    if longest <= resolution as usize {
        return;
    }
    let scale = resolution as f64 / longest as f64;
    let width = ((image.width as f64 * scale).round() as usize).max(1);
    let height = ((image.height as f64 * scale).round() as usize).max(1);
    let mut buffer = image.to_buffer();
    // Resize in premultiplied alpha, like sharp, so transparent pixels do not
    // bleed dark halos into the edges.
    let has_alpha = buffer.pixels().any(|pixel| pixel[3] < 255);
    if has_alpha {
        for pixel in buffer.pixels_mut() {
            let alpha = pixel[3] as u32;
            for channel in 0..3 {
                pixel[channel] = ((pixel[channel] as u32 * alpha + 127) / 255) as u8;
            }
        }
    }
    let mut resized = image::imageops::resize(
        &buffer,
        width as u32,
        height as u32,
        image::imageops::FilterType::Lanczos3,
    );
    if has_alpha {
        for pixel in resized.pixels_mut() {
            let alpha = pixel[3] as u32;
            for channel in 0..3 {
                if let Some(value) = (pixel[channel] as u32 * 255 + alpha / 2).checked_div(alpha) {
                    pixel[channel] = value.min(255) as u8;
                }
            }
        }
    }
    *image = RgbaImage::from_buffer(resized);
}

/// Resize a decoded image to a maximum longest edge, preserving its aspect ratio
/// and using premultiplied-alpha interpolation for transparent edges.
pub fn resize_to_resolution(image: &mut RgbaImage, resolution: u32) {
    resize(image, resolution.max(1));
}

/// Flood-fill the border color away and return the average border color,
/// mirroring the browser implementation.
pub fn remove_edge_background(image: &mut RgbaImage) -> [u8; 3] {
    let (width, height) = (image.width, image.height);
    let count = width * height;
    let mut seen = vec![false; count];
    let mut queue = vec![0usize; count];
    let mut edges = Vec::with_capacity(2 * width + 2 * height);
    for x in 0..width {
        edges.push(x);
        edges.push((height - 1) * width + x);
    }
    for y in 1..height.saturating_sub(1) {
        edges.push(y * width);
        edges.push(y * width + width - 1);
    }
    let mut red = 0u64;
    let mut green = 0u64;
    let mut blue = 0u64;
    let mut opaque_len = 0u64;
    for &index in &edges {
        if image.data[index * 4 + 3] < 16 {
            continue;
        }
        red += image.data[index * 4] as u64;
        green += image.data[index * 4 + 1] as u64;
        blue += image.data[index * 4 + 2] as u64;
        opaque_len += 1;
    }
    if opaque_len == 0 {
        return [255, 255, 255];
    }
    let (red, green, blue) = (
        (red / opaque_len) as i32,
        (green / opaque_len) as i32,
        (blue / opaque_len) as i32,
    );

    let mut head = 0usize;
    let mut tail = 0usize;
    for &index in &edges {
        if !seen[index] {
            seen[index] = true;
            queue[tail] = index;
            tail += 1;
        }
    }
    while head < tail {
        let index = queue[head];
        head += 1;
        let offset = index * 4;
        let transparent = image.data[offset + 3] < 16;
        if !transparent {
            let delta = (image.data[offset] as i32 - red).abs()
                + (image.data[offset + 1] as i32 - green).abs()
                + (image.data[offset + 2] as i32 - blue).abs();
            if delta > 72 {
                continue;
            }
            image.data[offset + 3] = 0;
        }
        let x = index % width;
        let add = |neighbor: usize, seen: &mut [bool], queue: &mut [usize], tail: &mut usize| {
            if !seen[neighbor] {
                seen[neighbor] = true;
                queue[*tail] = neighbor;
                *tail += 1;
            }
        };
        if x > 0 {
            add(index - 1, &mut seen, &mut queue, &mut tail);
        }
        if x + 1 < width {
            add(index + 1, &mut seen, &mut queue, &mut tail);
        }
        if index >= width {
            add(index - width, &mut seen, &mut queue, &mut tail);
        }
        if index + width < count {
            add(index + width, &mut seen, &mut queue, &mut tail);
        }
    }
    [red as u8, green as u8, blue as u8]
}

struct CheckerboardCandidate {
    pitch: usize,
    phase_x: usize,
    phase_y: usize,
    colors: [[u8; 3]; 2],
    first_is_even: bool,
    confidence: f64,
}

fn recover_checkerboard_background(image: &mut RgbaImage) -> bool {
    let (width, height) = (image.width, image.height);
    if width < 24 || height < 24 {
        return false;
    }
    let color_at = |x: usize, y: usize| {
        let offset = (y * width + x) * 4;
        [
            image.data[offset],
            image.data[offset + 1],
            image.data[offset + 2],
        ]
    };
    let near = |actual: [u8; 3], expected: [u8; 3]| {
        actual
            .iter()
            .zip(expected)
            .all(|(a, b)| a.abs_diff(b) <= 14)
    };
    let neutral = |color: [u8; 3]| {
        let low = *color.iter().min().unwrap_or(&0);
        let high = *color.iter().max().unwrap_or(&0);
        high - low <= 16 && low >= 96
    };

    let mut best: Option<CheckerboardCandidate> = None;
    let max_pitch = (width.min(height) / 4).min(64);
    for pitch in 4..=max_pitch {
        let sample_step = (pitch / 4).max(1);
        for phase_y in 0..pitch {
            let sample_y = (pitch / 2 + pitch - phase_y) % pitch;
            for phase_x in 0..pitch {
                let sample_x = (pitch / 2 + pitch - phase_x) % pitch;
                let a = color_at(sample_x, sample_y);
                let b = color_at(sample_x + pitch, sample_y);
                let brightness_gap = a[0].abs_diff(b[0]);
                if !neutral(a) || !neutral(b) || !(24..=104).contains(&brightness_gap) {
                    continue;
                }
                let a_is_even =
                    ((sample_x + phase_x) / pitch + (sample_y + phase_y) / pitch) % 2 == 0;
                let mut matches = 0usize;
                let mut border = 0usize;
                for x in (0..width).step_by(sample_step) {
                    for y in [0, height - 1] {
                        let even = ((x + phase_x) / pitch + (y + phase_y) / pitch) % 2 == 0;
                        let expected = if even == a_is_even { a } else { b };
                        matches += usize::from(near(color_at(x, y), expected));
                        border += 1;
                    }
                }
                for y in (1..height.saturating_sub(1)).step_by(sample_step) {
                    for x in [0, width - 1] {
                        let even = ((x + phase_x) / pitch + (y + phase_y) / pitch) % 2 == 0;
                        let expected = if even == a_is_even { a } else { b };
                        matches += usize::from(near(color_at(x, y), expected));
                        border += 1;
                    }
                }
                let confidence = matches as f64 / border as f64;
                if confidence >= 0.72
                    && best
                        .as_ref()
                        .is_none_or(|current| confidence > current.confidence)
                {
                    best = Some(CheckerboardCandidate {
                        pitch,
                        phase_x,
                        phase_y,
                        colors: [a, b],
                        first_is_even: a_is_even,
                        confidence,
                    });
                }
            }
        }
    }
    let Some(CheckerboardCandidate {
        pitch,
        phase_x,
        phase_y,
        colors: [a, b],
        first_is_even: a_is_even,
        ..
    }) = best
    else {
        return false;
    };

    // Checker colors form separate cell-sized components. Erase only enclosed,
    // small components; the ordinary edge flood keeps ownership of the canvas border.
    let count = width * height;
    let mut candidate = vec![false; count];
    for y in 0..height {
        for x in 0..width {
            let even = ((x + phase_x) / pitch + (y + phase_y) / pitch) % 2 == 0;
            let expected = if even == a_is_even { a } else { b };
            let index = y * width + x;
            candidate[index] = image.data[index * 4 + 3] >= 16 && near(color_at(x, y), expected);
        }
    }
    let mut visited = vec![false; count];
    let max_component = count / 4;
    let mut changed = false;
    for start in 0..count {
        if !candidate[start] || visited[start] {
            continue;
        }
        let mut queue = vec![start];
        visited[start] = true;
        let mut component = Vec::new();
        let mut touches_edge = false;
        let mut cursor = 0;
        while cursor < queue.len() {
            let index = queue[cursor];
            cursor += 1;
            component.push(index);
            let x = index % width;
            let y = index / width;
            touches_edge |= x == 0 || y == 0 || x + 1 == width || y + 1 == height;
            let mut add_neighbor = |neighbor: usize| {
                if candidate[neighbor] && !visited[neighbor] {
                    visited[neighbor] = true;
                    queue.push(neighbor);
                }
            };
            if x > 0 {
                add_neighbor(index - 1);
            }
            if x + 1 < width {
                add_neighbor(index + 1);
            }
            if y > 0 {
                add_neighbor(index - width);
            }
            if y + 1 < height {
                add_neighbor(index + width);
            }
        }
        if !touches_edge && component.len() <= max_component {
            for index in component {
                image.data[index * 4 + 3] = 0;
                changed = true;
            }
        }
    }
    changed
}

const BUCKET_COUNT: usize = 32 * 32 * 32;

#[inline]
fn bucket_index(r: u8, g: u8, b: u8) -> usize {
    (((r as usize) >> 3) << 10) | (((g as usize) >> 3) << 5) | ((b as usize) >> 3)
}

pub(crate) fn palette_for(
    image: &RgbaImage,
    count: usize,
    mode: PaletteMode,
    monochrome: bool,
    quantizer: Quantizer,
) -> Vec<[u8; 3]> {
    // Minimal keeps roughly half of the requested palette budget, still
    // allowing two colors for foreground/background contrast.
    let count = if mode == PaletteMode::Minimal {
        count.div_ceil(2).max(2)
    } else {
        count
    };
    let mut histogram = vec![(0u64, 0u64, 0u64, 0u64); BUCKET_COUNT];
    for pixel in image.data.as_chunks::<4>().0 {
        if pixel[3] < 16 {
            continue;
        }
        let entry = &mut histogram[bucket_index(pixel[0], pixel[1], pixel[2])];
        entry.0 += 1;
        entry.1 += pixel[0] as u64;
        entry.2 += pixel[1] as u64;
        entry.3 += pixel[2] as u64;
    }
    let mut samples: Vec<([u8; 3], u64)> = histogram
        .into_iter()
        .filter(|(weight, _, _, _)| *weight > 0)
        .map(|(weight, red, green, blue)| {
            (
                [
                    (red / weight) as u8,
                    (green / weight) as u8,
                    (blue / weight) as u8,
                ],
                weight,
            )
        })
        .collect();
    if monochrome {
        // A fixed ramp wastes shades on empty ranges; k-means over the actual
        // luminance histogram puts them where the image has tone.
        let mut shades = [0u64; 256];
        for (color, weight) in samples {
            let gray =
                (0.2126 * color[0] as f64 + 0.7152 * color[1] as f64 + 0.0722 * color[2] as f64)
                    .round()
                    .clamp(0.0, 255.0) as usize;
            shades[gray] += weight;
        }
        samples = shades
            .into_iter()
            .enumerate()
            .filter(|(_, weight)| *weight > 0)
            .map(|(gray, weight)| ([gray as u8, gray as u8, gray as u8], weight))
            .collect();
    }
    samples.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    if samples.len() <= count {
        return samples.into_iter().map(|sample| sample.0).collect();
    }

    // Seed with the heaviest bucket, then the bucket that is both heavy and far
    // from everything already chosen. Vivid mode discounts weight so a small
    // but distinct cluster can still win; balanced keeps common colors ahead.
    let spread = |weight: u64| -> f64 {
        if mode == PaletteMode::Vivid {
            (weight as f64).sqrt()
        } else {
            weight as f64
        }
    };
    let mut centers: Vec<[f64; 3]> = vec![sample_center(samples[0].0, quantizer)];
    let mut nearest: Vec<f64> = samples
        .iter()
        .map(|sample| distance_sq(sample.0, centers[0], quantizer))
        .collect();
    while centers.len() < count {
        let mut best = 0usize;
        let mut best_score = -1.0f64;
        for (index, sample) in samples.iter().enumerate() {
            let score = nearest[index] * spread(sample.1);
            if score > best_score {
                best_score = score;
                best = index;
            }
        }
        if best_score <= 0.0 {
            break;
        }
        let center = sample_center(samples[best].0, quantizer);
        for (index, sample) in samples.iter().enumerate() {
            nearest[index] = nearest[index].min(distance_sq(sample.0, center, quantizer));
        }
        centers.push(center);
    }

    // Lloyd iterations settle each center on the mean of the buckets that
    // belong to it, removing the histogram grid's bias toward its bucket edges.
    // Histogram mode keeps the seeded histogram centers as-is (matching the
    // original converter); K-means refines them iteratively.
    if matches!(quantizer, Quantizer::Kmeans | Quantizer::Oklab) {
        for _ in 0..8 {
            let mut sums = vec![[0.0f64; 3]; centers.len()];
            let mut weights = vec![0u64; centers.len()];
            for sample in &samples {
                let index = nearest_index(sample.0, &centers, quantizer);
                let point = sample_center(sample.0, quantizer);
                let weight = sample.1 as f64;
                for channel in 0..3 {
                    sums[index][channel] += point[channel] * weight;
                }
                weights[index] += sample.1;
            }
            let mut moved = 0.0f64;
            for (index, center) in centers.iter_mut().enumerate() {
                if weights[index] > 0 {
                    let weight = weights[index] as f64;
                    for channel in 0..3 {
                        let next = sums[index][channel] / weight;
                        moved = moved.max((next - center[channel]).abs());
                        center[channel] = next;
                    }
                }
            }
            // Centers have settled: the next assignment would be identical, so
            // further iterations cannot change the palette.
            if moved < 1e-3 {
                break;
            }
        }
    }

    // Centers that converged onto the same color collapse into one layer, and
    // the rest are ranked by how many pixels they explain (background first).
    let mut merged: Vec<[f64; 3]> = Vec::new();
    for center in centers {
        if let Some(entry) = merged.iter_mut().find(|entry| {
            let threshold = if quantizer == Quantizer::Oklab {
                0.0004
            } else {
                12.0 * 12.0
            };
            distance_between(**entry, center) < threshold
        }) {
            for channel in 0..3 {
                entry[channel] = (entry[channel] + center[channel]) / 2.0;
            }
        } else {
            merged.push(center);
        }
    }
    let mut palette: Vec<([u8; 3], u64)> = merged
        .iter()
        .enumerate()
        .map(|(index, center)| {
            let color = [
                center[0].round().clamp(0.0, 255.0) as u8,
                center[1].round().clamp(0.0, 255.0) as u8,
                center[2].round().clamp(0.0, 255.0) as u8,
            ];
            let weight = samples
                .iter()
                .filter(|sample| nearest_index(sample.0, &merged, quantizer) == index)
                .map(|sample| sample.1)
                .sum();
            (
                if quantizer == Quantizer::Oklab {
                    oklab_to_rgb(*center)
                } else {
                    color
                },
                weight,
            )
        })
        .collect();
    palette.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    palette.dedup_by(|a, b| a.0 == b.0);
    palette.into_iter().map(|entry| entry.0).collect()
}

fn sample_center(color: [u8; 3], quantizer: Quantizer) -> [f64; 3] {
    if quantizer == Quantizer::Oklab {
        rgb_to_oklab(color)
    } else {
        [color[0] as f64, color[1] as f64, color[2] as f64]
    }
}

fn distance_sq(color: [u8; 3], center: [f64; 3], quantizer: Quantizer) -> f64 {
    let point = sample_center(color, quantizer);
    let dr = point[0] - center[0];
    let dg = point[1] - center[1];
    let db = point[2] - center[2];
    dr * dr + dg * dg + db * db
}

pub(crate) fn rgb_to_oklab(color: [u8; 3]) -> [f64; 3] {
    let linear = color.map(|value| {
        let value = value as f64 / 255.0;
        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    });
    let l = 0.4122214708 * linear[0] + 0.5363325363 * linear[1] + 0.0514459929 * linear[2];
    let m = 0.2119034982 * linear[0] + 0.6806995451 * linear[1] + 0.1073969566 * linear[2];
    let s = 0.0883024619 * linear[0] + 0.2817188376 * linear[1] + 0.6299787005 * linear[2];
    let l = l.cbrt();
    let m = m.cbrt();
    let s = s.cbrt();
    [
        0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s,
        1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s,
        0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s,
    ]
}

pub(crate) fn color_distance_oklab(a: [u8; 3], b: [u8; 3]) -> f64 {
    let a = rgb_to_oklab(a);
    let b = rgb_to_oklab(b);
    a.iter()
        .zip(b.iter())
        .map(|(left, right)| ((left - right) * 100.0).powi(2))
        .sum::<f64>()
        .sqrt()
}

fn oklab_to_rgb(color: [f64; 3]) -> [u8; 3] {
    let l = (color[0] + 0.3963377774 * color[1] + 0.2158037573 * color[2]).powi(3);
    let m = (color[0] - 0.1055613458 * color[1] - 0.0638541728 * color[2]).powi(3);
    let s = (color[0] - 0.0894841775 * color[1] - 1.2914855480 * color[2]).powi(3);
    let linear = [
        4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
        -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
        -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s,
    ];
    linear.map(|value| {
        let value = value.clamp(0.0, 1.0);
        let srgb = if value <= 0.0031308 {
            value * 12.92
        } else {
            1.055 * value.powf(1.0 / 2.4) - 0.055
        };
        (srgb * 255.0).round().clamp(0.0, 255.0) as u8
    })
}

fn distance_between(a: [f64; 3], b: [f64; 3]) -> f64 {
    let dr = a[0] - b[0];
    let dg = a[1] - b[1];
    let db = a[2] - b[2];
    dr * dr + dg * dg + db * db
}

fn nearest_index(color: [u8; 3], centers: &[[f64; 3]], quantizer: Quantizer) -> usize {
    let mut best = 0;
    let mut best_distance = f64::INFINITY;
    for (index, center) in centers.iter().enumerate() {
        let distance = distance_sq(color, *center, quantizer);
        if distance < best_distance {
            best_distance = distance;
            best = index;
        }
    }
    best
}

fn closest_color(r: u8, g: u8, b: u8, palette: &[[u8; 3]]) -> [u8; 3] {
    let mut best = palette[0];
    let mut distance = u32::MAX;
    for color in palette {
        let dr = r as i32 - color[0] as i32;
        let dg = g as i32 - color[1] as i32;
        let db = b as i32 - color[2] as i32;
        let candidate = (dr * dr + dg * dg + db * db) as u32;
        if candidate < distance {
            distance = candidate;
            best = *color;
        }
    }
    best
}

/// Apply shared raster preparation without assigning a palette. Region-aware
/// tracers need the original prepared colors to fit gradients before quantizing.
pub fn prepare_source(
    mut input: RgbaImage,
    settings: &Settings,
) -> Result<(RgbaImage, Option<[u8; 3]>)> {
    let settings = settings.clamped();
    if settings.monochrome {
        grayscale(&mut input);
    }
    adjust_input(&mut input, &settings);
    blur(&mut input, settings.cleanup as f32 * 0.3);
    resize(&mut input, settings.resolution);
    if settings.recover_checkerboard {
        recover_checkerboard_background(&mut input);
    }
    let background = if settings.remove_background {
        Some(remove_edge_background(&mut input))
    } else {
        None
    };
    Ok((input, background))
}

/// Grayscale, blur, resize, background removal and palette assignment.
pub fn prepare(input: RgbaImage, settings: &Settings) -> Result<Prepared> {
    let settings = settings.clamped();
    let (input, background) = prepare_source(input, &settings)?;
    let gradient = detect_with_options(&input, GradientOptions::from_settings(&settings));
    let palette = palette_for(
        &input,
        settings.quantize_k as usize,
        settings.palette_mode,
        settings.monochrome,
        settings.quantizer,
    );
    if palette.is_empty() {
        return Err(Error::EmptyImage);
    }
    let mut data = vec![0u8; input.data.len()];
    // Nearest-palette lookups are cached per 5-bit color bucket in a flat LUT:
    // big images have millions of pixels but at most 32,768 distinct buckets.
    let use_cache = palette.len() > 32;
    let mut cache = if use_cache {
        vec![[0u8; 4]; BUCKET_COUNT]
    } else {
        Vec::new()
    };
    for (index, pixel) in input.data.as_chunks::<4>().0.iter().enumerate() {
        if pixel[3] < 16 {
            continue;
        }
        let color = if use_cache {
            let key = bucket_index(pixel[0], pixel[1], pixel[2]);
            let entry = &mut cache[key];
            if entry[3] != 0 {
                [entry[0], entry[1], entry[2]]
            } else {
                let color = closest_color(pixel[0], pixel[1], pixel[2], &palette);
                *entry = [color[0], color[1], color[2], 1];
                color
            }
        } else {
            closest_color(pixel[0], pixel[1], pixel[2], &palette)
        };
        data[index * 4] = color[0];
        data[index * 4 + 1] = color[1];
        data[index * 4 + 2] = color[2];
        data[index * 4 + 3] = 255;
    }
    Ok(Prepared {
        image: RgbaImage {
            width: input.width,
            height: input.height,
            data,
        },
        palette,
        background,
        gradient,
    })
}

/// Pixels grouped by palette entry, with the border-derived background layer.
/// Matches the layer model of the original server so each layer can be traced
/// as an independent black-and-white mask.
pub struct PreparedLayers {
    pub width: usize,
    pub height: usize,
    pub palette: Vec<[u8; 3]>,
    pub background_index: Option<usize>,
    pub layers: Vec<Vec<u32>>,
    /// Set when the whole image is explained by one smooth color ramp.
    pub gradient: Option<Gradient>,
}

pub(crate) fn closest_index(r: u8, g: u8, b: u8, palette: &[[u8; 3]]) -> usize {
    let mut best = 0usize;
    let mut distance = u32::MAX;
    for (index, color) in palette.iter().enumerate() {
        let dr = r as i32 - color[0] as i32;
        let dg = g as i32 - color[1] as i32;
        let db = b as i32 - color[2] as i32;
        let candidate = (dr * dr + dg * dg + db * db) as u32;
        if candidate < distance {
            distance = candidate;
            best = index;
        }
    }
    best
}

fn border_background_index(
    assignments: &[i16],
    width: usize,
    height: usize,
    palette_len: usize,
) -> Option<usize> {
    let mut counts = vec![0u32; palette_len];
    for x in 0..width {
        for y in [0, height - 1] {
            let index = assignments[y * width + x];
            if index >= 0 {
                counts[index as usize] += 1;
            }
        }
    }
    for y in 1..height.saturating_sub(1) {
        for x in [0, width - 1] {
            let index = assignments[y * width + x];
            if index >= 0 {
                counts[index as usize] += 1;
            }
        }
    }
    let border = counts.iter().map(|count| *count as u64).sum::<u64>();
    let (index, count) = counts.iter().enumerate().max_by_key(|(_, count)| **count)?;
    // The background has to dominate the border; a busy border has none.
    if (*count as f64) < border as f64 * 0.15 {
        None
    } else {
        Some(index)
    }
}

/// Preprocess exactly like `prepare`, but keep the per-layer pixel groups and
/// the most common border color so Potrace can trace each layer separately.
pub fn prepare_layers(mut input: RgbaImage, settings: &Settings) -> Result<PreparedLayers> {
    let settings = settings.clamped();
    if settings.monochrome {
        grayscale(&mut input);
    }
    adjust_input(&mut input, &settings);
    blur(&mut input, settings.cleanup as f32 * 0.3);
    resize(&mut input, settings.resolution);
    let recovered_checkerboard =
        settings.recover_checkerboard && recover_checkerboard_background(&mut input);
    if recovered_checkerboard && settings.remove_background {
        remove_edge_background(&mut input);
    }
    let gradient = detect_with_options(&input, GradientOptions::from_settings(&settings));
    let palette = palette_for(
        &input,
        settings.quantize_k as usize,
        settings.palette_mode,
        settings.monochrome,
        settings.quantizer,
    );
    if palette.is_empty() {
        return Err(Error::EmptyImage);
    }
    let (width, height) = (input.width, input.height);
    let mut assignments = vec![-1i16; width * height];
    let use_cache = palette.len() > 32;
    let mut cache = if use_cache {
        vec![-2i16; BUCKET_COUNT]
    } else {
        Vec::new()
    };
    let mut counts = vec![0usize; palette.len()];
    for (pixel, chunk) in input.data.as_chunks::<4>().0.iter().enumerate() {
        if chunk[3] < 16 {
            continue;
        }
        let assigned = if use_cache {
            let key = bucket_index(chunk[0], chunk[1], chunk[2]);
            let cached = cache[key];
            if cached != -2 {
                cached
            } else {
                let index = closest_index(chunk[0], chunk[1], chunk[2], &palette) as i16;
                cache[key] = index;
                index
            }
        } else {
            closest_index(chunk[0], chunk[1], chunk[2], &palette) as i16
        };
        assignments[pixel] = assigned;
        if assigned >= 0 {
            counts[assigned as usize] += 1;
        }
    }
    // A single color is the whole image: dropping it as "background" would
    // leave nothing to draw.
    let background_index = if settings.remove_background && palette.len() > 1 {
        border_background_index(&assignments, width, height, palette.len())
    } else {
        None
    };
    let mut layers: Vec<Vec<u32>> = counts.into_iter().map(Vec::with_capacity).collect();
    for (pixel, assignment) in assignments.iter().enumerate() {
        if *assignment >= 0 {
            layers[*assignment as usize].push(pixel as u32);
        }
    }
    Ok(PreparedLayers {
        width,
        height,
        palette,
        background_index,
        layers,
        gradient,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(width: usize, height: usize, pixels: &[[u8; 4]]) -> RgbaImage {
        RgbaImage::new(width, height, pixels.concat()).unwrap()
    }

    #[test]
    fn checkerboard_recovery_removes_enclosed_grid_cells_and_keeps_white_art() {
        let (width, height, pitch) = (96usize, 96usize, 12usize);
        let mut pixels = Vec::with_capacity(width * height);
        for y in 0..height {
            for x in 0..width {
                let gray = if (x / pitch + y / pitch) % 2 == 0 {
                    190
                } else {
                    230
                };
                pixels.push([gray, gray, gray, 255]);
            }
        }
        for y in 20..76 {
            for x in 20..76 {
                if !(24..72).contains(&x) || !(24..72).contains(&y) {
                    pixels[y * width + x] = [20, 20, 20, 255];
                }
            }
        }
        for y in 40..56 {
            for x in 40..56 {
                pixels[y * width + x] = [255, 255, 255, 255];
            }
        }
        let mut raster = image(width, height, &pixels);
        assert!(recover_checkerboard_background(&mut raster));
        assert_eq!(raster.data[(30 * width + 30) * 4 + 3], 0);
        assert_eq!(raster.data[(45 * width + 45) * 4 + 3], 255);
        assert_eq!(raster.data[3], 255); // Edge pixels remain for the ordinary border flood.
    }

    #[test]
    fn checkerboard_recovery_leaves_flat_pale_background_untouched() {
        let mut raster = image(48, 48, &[[214, 214, 214, 255]; 48 * 48]);
        let before = raster.clone();
        assert!(!recover_checkerboard_background(&mut raster));
        assert_eq!(raster, before);
    }

    #[test]
    fn checkerboard_recovery_handles_offset_jpeg_grid_and_preserves_white_art() {
        use image::ImageEncoder;

        let (width, height) = (96usize, 96usize);
        for (pitch, phase_x, phase_y) in [(8usize, 0usize, 0usize), (12, 5, 7), (20, 13, 9)] {
            let mut pixels = Vec::with_capacity(width * height);
            for y in 0..height {
                for x in 0..width {
                    let gray = if ((x + phase_x) / pitch + (y + phase_y) / pitch) % 2 == 0 {
                        190
                    } else {
                        230
                    };
                    pixels.push([gray, gray, gray, 255]);
                }
            }
            for y in 20..76 {
                for x in 20..76 {
                    if !(24..72).contains(&x) || !(24..72).contains(&y) {
                        pixels[y * width + x] = [20, 20, 20, 255];
                    }
                }
            }
            for y in 40..56 {
                for x in 40..56 {
                    pixels[y * width + x] = [255, 255, 255, 255];
                }
            }
            let source = image(width, height, &pixels).to_buffer();
            let rgb: Vec<u8> = source
                .pixels()
                .flat_map(|pixel| pixel.0[..3].iter().copied())
                .collect();
            let mut jpeg = Vec::new();
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 96)
                .write_image(
                    &rgb,
                    width as u32,
                    height as u32,
                    image::ExtendedColorType::Rgb8,
                )
                .unwrap();
            let mut decoded = crate::native::decode(&jpeg).unwrap();
            let sample_x = (24..72)
                .find(|x| (x + phase_x) % pitch == pitch / 2)
                .unwrap();
            let sample_y = (24..72)
                .find(|y| (y + phase_y) % pitch == pitch / 2)
                .unwrap();
            let sample_x = if (40..56).contains(&sample_x) {
                sample_x + pitch
            } else {
                sample_x
            };
            let sample_y = if (40..56).contains(&sample_y) {
                sample_y + pitch
            } else {
                sample_y
            };
            let checker_index = (sample_y * width + sample_x) as u32;
            let white_index = (45 * width + 45) as u32;
            let prepared = prepare_layers(
                decoded.clone(),
                &Settings {
                    remove_background: true,
                    recover_checkerboard: true,
                    ..Settings::default()
                },
            )
            .unwrap();
            assert!(
                prepared
                    .layers
                    .iter()
                    .all(|layer| !layer.contains(&checker_index)),
                "pitch={pitch}"
            );
            assert!(prepared.layers.iter().all(|layer| !layer.contains(&0)));
            assert!(
                prepared
                    .layers
                    .iter()
                    .any(|layer| layer.contains(&white_index)),
                "pitch={pitch}"
            );
            assert!(
                recover_checkerboard_background(&mut decoded),
                "pitch={pitch}"
            );
            assert_eq!(
                decoded.data[(sample_y * width + sample_x) * 4 + 3],
                0,
                "pitch={pitch}"
            );
            assert_eq!(
                decoded.data[(45 * width + 45) * 4 + 3],
                255,
                "pitch={pitch}"
            );
            assert_eq!(decoded.data[3], 255, "pitch={pitch}");
        }
    }

    #[test]
    fn rgba_image_rejects_dimension_and_byte_length_overflow() {
        assert!(RgbaImage::new(usize::MAX, 2, Vec::new()).is_err());

        #[cfg(target_pointer_width = "64")]
        {
            assert!(RgbaImage::new(1usize << 31, 1usize << 31, Vec::new()).is_err());
            assert!(RgbaImage::new(u32::MAX as usize + 1, 1, Vec::new()).is_err());
        }
    }

    #[test]
    fn clamps_and_resizes_to_the_resolution() {
        let pixels = vec![[255u8, 0, 0, 255]; 200 * 100];
        let prepared = prepare(
            image(200, 100, &pixels),
            &Settings {
                resolution: 400,
                ..Settings::default()
            },
        )
        .unwrap();
        assert_eq!((prepared.image.width, prepared.image.height), (200, 100));

        let prepared = prepare(
            image(200, 100, &pixels),
            &Settings {
                resolution: 1500,
                ..Settings::default()
            },
        )
        .unwrap();
        assert_eq!((prepared.image.width, prepared.image.height), (200, 100));
    }

    #[test]
    fn removes_the_edge_background() {
        let mut pixels = vec![[255u8, 255, 255, 255]; 10 * 10];
        for y in 4..6 {
            for x in 4..6 {
                pixels[y * 10 + x] = [0, 0, 0, 255];
            }
        }
        let mut img = image(10, 10, &pixels);
        let background = remove_edge_background(&mut img);
        assert_eq!(background, [255, 255, 255]);
        assert_eq!(img.data[3], 0);
        assert_eq!(img.data[(5 * 10 + 5) * 4 + 3], 255);
    }

    #[test]
    fn remove_edge_background_ignores_erased_transparent_border_pixels() {
        let mut pixels = vec![[255u8, 255, 255, 255]; 12 * 12];
        // Erase the entire top border and left edge to transparent black [0,0,0,0].
        for x in 0..12 {
            pixels[x] = [0, 0, 0, 0];
            pixels[12 + x] = [0, 0, 0, 0];
        }
        for y in 0..12 {
            pixels[y * 12] = [0, 0, 0, 0];
        }
        // Solid subject inside.
        for y in 5..8 {
            for x in 5..8 {
                pixels[y * 12 + x] = [10, 10, 10, 255];
            }
        }
        let mut raster = image(12, 12, &pixels);
        let bg = remove_edge_background(&mut raster);
        assert_eq!(bg, [255, 255, 255]);
        // White background adjacent to the erased border must still be removed.
        assert_eq!(raster.data[(2 * 12 + 2) * 4 + 3], 0);
        // Inner dark subject remains opaque.
        assert_eq!(raster.data[(6 * 12 + 6) * 4 + 3], 255);
    }

    #[test]
    fn prepare_detects_a_ramp_and_removes_a_background() {
        let ramp = image(
            64,
            8,
            &(0..64 * 8)
                .map(|index| {
                    let value = ((index % 64) * 4) as u8;
                    [value, value, value, 255]
                })
                .collect::<Vec<_>>(),
        );
        assert!(prepare(ramp, &Settings::default())
            .unwrap()
            .gradient
            .is_some());

        let mut pixels = vec![[255u8, 255, 255, 255]; 16 * 16];
        for y in 4..12 {
            for x in 4..12 {
                pixels[y * 16 + x] = [200, 30, 30, 255];
            }
        }
        let prepared = prepare(
            image(16, 16, &pixels),
            &Settings {
                remove_background: true,
                ..Settings::default()
            },
        )
        .unwrap();
        assert!(prepared.background.is_some());
    }

    #[test]
    fn a_busy_border_has_no_background_index() {
        let (width, height) = (8, 8);
        let mut assignments = vec![0i16; width * height];
        let mut next = 0;
        for x in 0..width {
            assignments[x] = next % 8;
            next += 1;
            assignments[(height - 1) * width + x] = next % 8;
            next += 1;
        }
        for y in 0..height {
            assignments[y * width] = next % 8;
            next += 1;
            assignments[y * width + width - 1] = next % 8;
            next += 1;
        }
        assert_eq!(
            border_background_index(&assignments, width, height, 8),
            None
        );
    }

    #[test]
    fn a_uniform_border_is_the_background() {
        let assignments = vec![0i16; 8 * 8];
        assert_eq!(border_background_index(&assignments, 8, 8, 2), Some(0));
    }

    #[test]
    fn large_palettes_use_the_assignment_cache() {
        let pixels = image(
            64,
            64,
            &(0..64 * 64)
                .map(|index| {
                    let (x, y) = (index % 64, index / 64);
                    if index == 0 {
                        [0, 0, 0, 0]
                    } else {
                        [(x * 4) as u8, (y * 4) as u8, ((x + y) * 2) as u8, 255]
                    }
                })
                .collect::<Vec<_>>(),
        );
        let prepared = prepare_layers(
            pixels,
            &Settings {
                quantize_k: 48,
                ..Settings::default()
            },
        )
        .unwrap();
        assert!(prepared.palette.len() > 32);
    }

    #[test]
    fn fully_transparent_input_is_an_error() {
        let pixels = vec![[0u8, 0, 0, 0]; 16];
        assert!(matches!(
            prepare_layers(image(4, 4, &pixels), &Settings::default()),
            Err(Error::EmptyImage)
        ));
    }

    #[test]
    fn resizes_transparent_images_in_premultiplied_alpha() {
        let mut img = image(4, 4, &[[200u8, 100, 50, 128]; 16]);
        resize(&mut img, 2);
        assert_eq!((img.width, img.height), (2, 2));
        assert!(img.data[0] > 150);
        assert!(img.data[3] > 0);
    }

    #[test]
    fn public_resize_keeps_large_source_aspect_ratio() {
        let mut img = RgbaImage::new(1400, 900, vec![255; 1400 * 900 * 4]).unwrap();
        resize_to_resolution(&mut img, 700);
        assert_eq!((img.width, img.height), (700, 450));
    }

    #[test]
    fn vivid_palette_prefers_distinct_colors() {
        let mut pixels = Vec::new();
        for _ in 0..100 {
            pixels.push([250, 0, 0, 255]);
        }
        for _ in 0..5 {
            pixels.push([0, 0, 250, 255]);
        }
        let img = image(105, 1, &pixels);
        let balanced = palette_for(&img, 2, PaletteMode::Balanced, false, Quantizer::Histogram);
        let vivid = palette_for(&img, 2, PaletteMode::Vivid, false, Quantizer::Histogram);
        assert_eq!(balanced[1], [0, 0, 250]);
        assert_eq!(vivid.len(), 2);
        assert!(vivid.contains(&[0, 0, 250]));
    }

    #[test]
    fn minimal_palette_uses_about_half_the_requested_color_budget() {
        let colors = [
            [240, 20, 20, 255],
            [20, 220, 20, 255],
            [20, 20, 240, 255],
            [240, 220, 20, 255],
            [220, 20, 220, 255],
            [20, 220, 220, 255],
            [80, 80, 80, 255],
            [240, 240, 240, 255],
        ];
        let image = image(8, 1, &colors);
        let minimal = palette_for(&image, 8, PaletteMode::Minimal, false, Quantizer::Histogram);

        assert_eq!(minimal.len(), 4);
    }

    #[test]
    fn rejects_invalid_dimensions() {
        assert!(matches!(
            RgbaImage::new(0, 1, Vec::new()),
            Err(Error::InvalidDimensions)
        ));
        assert!(matches!(
            RgbaImage::new(2, 2, vec![0; 4]),
            Err(Error::InvalidDimensions)
        ));
    }

    #[test]
    fn blur_with_no_sigma_is_a_no_op() {
        let mut img = image(2, 1, &[[1, 2, 3, 255], [4, 5, 6, 255]]);
        blur(&mut img, 0.0);
        assert_eq!(img.data, vec![1, 2, 3, 255, 4, 5, 6, 255]);
    }

    #[test]
    fn close_centers_merge_into_one_palette_color() {
        let pixels: Vec<[u8; 4]> = (0..100)
            .map(|index| match index % 4 {
                0 => [100, 100, 100, 255],
                1 => [105, 100, 100, 255],
                2 => [200, 0, 0, 255],
                _ => [210, 0, 0, 255],
            })
            .collect();
        let palette = palette_for(
            &image(10, 10, &pixels),
            3,
            PaletteMode::Balanced,
            false,
            Quantizer::Histogram,
        );
        assert_eq!(palette.len(), 2);
    }

    #[test]
    fn groups_pixels_into_layers_and_finds_the_background() {
        let mut pixels = vec![[255u8, 255, 255, 255]; 20 * 20];
        for y in 5..15 {
            for x in 5..15 {
                pixels[y * 20 + x] = [0, 0, 0, 255];
            }
        }
        let prepared = prepare_layers(
            image(20, 20, &pixels),
            &Settings {
                remove_background: true,
                ..Settings::default()
            },
        )
        .unwrap();
        assert_eq!(prepared.palette.len(), 2);
        let white = prepared
            .palette
            .iter()
            .position(|color| *color == [255, 255, 255])
            .unwrap();
        let black = prepared
            .palette
            .iter()
            .position(|color| *color == [0, 0, 0])
            .unwrap();
        assert_eq!(prepared.layers[black].len(), 100);
        assert_eq!(prepared.layers[white].len(), 300);
        assert_eq!(prepared.background_index, Some(white));
    }

    #[test]
    fn adjusts_input_contrast_brightness_and_threshold() {
        let pixels: Vec<[u8; 4]> = (0..16)
            .map(|index| {
                let value = (index * 16) as u8;
                [value, value, value, 255]
            })
            .collect();
        let mut raster = image(4, 4, &pixels);
        adjust_input(
            &mut raster,
            &Settings {
                pre_threshold: 100,
                ..Settings::default()
            },
        );
        assert!(raster
            .data
            .iter()
            .step_by(4)
            .all(|value| *value == 0 || *value == 255));

        let mut brighter = image(
            3,
            1,
            &[[100, 100, 100, 255], [10, 10, 10, 255], [50, 50, 50, 0]],
        );
        adjust_input(
            &mut brighter,
            &Settings {
                pre_contrast: 50,
                pre_brightness: 10,
                ..Settings::default()
            },
        );
        assert!(brighter.data[0] > 100);
        assert_eq!(&brighter.data[8..12], &[50, 50, 50, 0]);

        let mut inverted = image(2, 1, &[[20, 100, 255, 255], [0, 0, 0, 0]]);
        adjust_input(
            &mut inverted,
            &Settings {
                invert: true,
                ..Settings::default()
            },
        );
        assert_eq!(&inverted.data[0..4], &[235, 155, 0, 255]);
        assert_eq!(&inverted.data[4..8], &[0, 0, 0, 0]);
    }

    #[test]
    fn monochrome_palette_follows_the_luminance_histogram() {
        let pixels: Vec<[u8; 4]> = (0..100)
            .map(|index| {
                if index < 50 {
                    [255, 255, 255, 255]
                } else {
                    [0, 0, 0, 255]
                }
            })
            .collect();
        let palette = palette_for(
            &image(10, 10, &pixels),
            4,
            PaletteMode::Balanced,
            true,
            Quantizer::Histogram,
        );
        assert!(palette
            .iter()
            .all(|color| color[0] == color[1] && color[1] == color[2]));
        assert_eq!(palette.len(), 2);
        assert!(palette.contains(&[0, 0, 0]));
        assert!(palette.contains(&[255, 255, 255]));
    }

    #[test]
    fn blur_with_sigma_smooths() {
        let mut img = image(
            4,
            1,
            &[
                [0, 0, 0, 255],
                [255, 255, 255, 255],
                [255, 255, 255, 255],
                [0, 0, 0, 255],
            ],
        );
        blur(&mut img, 1.0);
        assert!(img.data[0] > 0);
    }

    #[test]
    fn fully_transparent_border_returns_white() {
        let mut img = image(4, 4, &[[0, 0, 0, 0]; 16]);
        assert_eq!(remove_edge_background(&mut img), [255, 255, 255]);
    }

    #[test]
    fn monochrome_prepare_layers_grayscales() {
        let prepared = prepare_layers(
            image(4, 4, &[[255u8, 0, 0, 255]; 16]),
            &Settings {
                monochrome: true,
                ..Settings::default()
            },
        )
        .unwrap();
        assert!(prepared
            .palette
            .iter()
            .all(|color| color[0] == color[1] && color[1] == color[2]));
    }

    #[test]
    fn prepare_grayscales_when_monochrome_is_set() {
        let prepared = prepare(
            image(4, 4, &[[255u8, 0, 0, 255]; 16]),
            &Settings {
                monochrome: true,
                ..Settings::default()
            },
        )
        .unwrap();
        assert!(prepared
            .palette
            .iter()
            .all(|color| color[0] == color[1] && color[1] == color[2]));
        assert!(prepared
            .image
            .data
            .chunks(4)
            .all(|pixel| pixel[0] == pixel[1] && pixel[1] == pixel[2]));
    }

    #[test]
    fn prepare_uses_the_assignment_cache_for_large_palettes() {
        let pixels: Vec<[u8; 4]> = (0..64 * 64)
            .map(|index| {
                let (x, y) = (index % 64, index / 64);
                if index == 0 {
                    [0, 0, 0, 0]
                } else {
                    [(x * 4) as u8, (y * 4) as u8, ((x + y) * 2) as u8, 255]
                }
            })
            .collect();
        let prepared = prepare(
            image(64, 64, &pixels),
            &Settings {
                quantize_k: 48,
                ..Settings::default()
            },
        )
        .unwrap();
        assert!(prepared.palette.len() > 32);
        // The cache path must assign every opaque pixel to an exact palette
        // color; transparent input pixels are skipped and stay transparent.
        assert!(prepared.image.data.chunks(4).all(
            |pixel| pixel[3] == 0 || prepared.palette.contains(&[pixel[0], pixel[1], pixel[2]])
        ));
    }

    #[test]
    fn kmeans_quantizer_refines_centers() {
        // Two tight clusters far apart; k-means should settle near their means.
        let mut pixels = Vec::new();
        for _ in 0..50 {
            pixels.push([10, 10, 10, 255]);
            pixels.push([240, 240, 240, 255]);
        }
        for _ in 0..10 {
            pixels.push([12, 11, 9, 255]);
            pixels.push([238, 241, 239, 255]);
        }
        let histogram = palette_for(
            &image(6, 20, &pixels),
            2,
            PaletteMode::Balanced,
            false,
            Quantizer::Histogram,
        );
        let kmeans = palette_for(
            &image(6, 20, &pixels),
            2,
            PaletteMode::Balanced,
            false,
            Quantizer::Kmeans,
        );
        assert_eq!(histogram.len(), 2);
        assert_eq!(kmeans.len(), 2);
        // K-means centers move toward cluster means; histogram keeps bucket means.
        assert!(kmeans[0][0] >= 10 && kmeans[0][0] <= 12);
        assert!(kmeans[1][0] >= 238 && kmeans[1][0] <= 240);
    }

    #[test]
    fn oklab_quantizer_is_deterministic_and_keeps_palette_in_srgb_range() {
        let mut pixels = Vec::new();
        for _ in 0..20 {
            pixels.extend([[232, 42, 35, 255], [28, 82, 211, 255], [244, 231, 88, 255]]);
        }
        let source = image(10, 6, &pixels);
        let first = palette_for(&source, 2, PaletteMode::Balanced, false, Quantizer::Oklab);
        let second = palette_for(&source, 2, PaletteMode::Balanced, false, Quantizer::Oklab);
        assert_eq!(first, second);
        assert_eq!(first.len(), 2);
        assert!(first.iter().all(|color| *color != [0, 0, 0]));
    }

    #[test]
    fn oklab_conversion_round_trips_srgb_primaries_and_neutrals() {
        for color in [
            [0, 0, 0],
            [255, 255, 255],
            [255, 0, 0],
            [0, 255, 0],
            [0, 0, 255],
            [128, 128, 128],
        ] {
            let converted = oklab_to_rgb(rgb_to_oklab(color));
            for (actual, expected) in converted.into_iter().zip(color) {
                assert!(actual.abs_diff(expected) <= 1, "{color:?} -> {converted:?}");
            }
        }
    }

    #[test]
    fn rejects_dimensions_that_overflow_usize() {
        // width * height overflows usize::MAX on 64-bit when both are huge.
        assert!(matches!(
            RgbaImage::new(usize::MAX, 2, Vec::new()),
            Err(Error::InvalidDimensions)
        ));
    }

    #[test]
    fn adjust_input_skips_fully_transparent_pixels() {
        let mut raster = image(2, 1, &[[0, 0, 0, 0], [255, 255, 255, 0]]);
        adjust_input(
            &mut raster,
            &Settings {
                pre_contrast: 50,
                pre_brightness: 20,
                ..Settings::default()
            },
        );
        // Transparent pixels are untouched; opaque ones are adjusted.
        assert_eq!(&raster.data[0..4], &[0, 0, 0, 0]);
        assert_eq!(&raster.data[4..8], &[255, 255, 255, 0]);
    }

    #[test]
    fn adjust_input_threshold_binarizes_luminance() {
        let mut raster = image(
            3,
            1,
            &[
                [200, 200, 200, 255],
                [50, 50, 50, 255],
                [128, 128, 128, 255],
            ],
        );
        adjust_input(
            &mut raster,
            &Settings {
                pre_threshold: 100,
                ..Settings::default()
            },
        );
        assert_eq!(&raster.data[0..4], &[255, 255, 255, 255]);
        assert_eq!(&raster.data[4..8], &[0, 0, 0, 255]);
        assert_eq!(&raster.data[8..12], &[255, 255, 255, 255]);
    }

    #[test]
    fn palette_for_returns_all_samples_when_count_exceeds_them() {
        let pixels: Vec<[u8; 4]> = (0..9)
            .map(|index| {
                let value = (index * 30) as u8;
                [value, value, value, 255]
            })
            .collect();
        let palette = palette_for(
            &image(3, 3, &pixels),
            16,
            PaletteMode::Balanced,
            false,
            Quantizer::Histogram,
        );
        // Every distinct bucket is a sample; count exceeds them, so all survive.
        assert_eq!(palette.len(), 9);
    }

    #[test]
    fn monochrome_palette_groups_by_luminance() {
        let pixels: Vec<[u8; 4]> = (0..100)
            .map(|index| {
                if index < 50 {
                    [255, 255, 255, 255]
                } else {
                    [0, 0, 0, 255]
                }
            })
            .collect();
        let palette = palette_for(
            &image(10, 10, &pixels),
            4,
            PaletteMode::Balanced,
            true,
            Quantizer::Histogram,
        );
        assert!(palette
            .iter()
            .all(|color| color[0] == color[1] && color[1] == color[2]));
        assert_eq!(palette.len(), 2);
    }
}
