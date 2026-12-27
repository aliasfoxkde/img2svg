use crate::gradient::{detect, GradientKind};
use crate::preprocess::RgbaImage;
use crate::settings::{GradientMode, PaletteMode, Settings, Tracer};

/// Heuristics over a decoded image, used to pick better starting settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImageProfile {
    pub resolution: u32,
    /// Total distinct 5-bit RGB buckets used by the palette builder.
    pub distinct_color_buckets: usize,
    /// Distinct 5-bit color buckets needed to cover 95% of visible pixels.
    pub color_buckets: usize,
    /// Share of pixels belonging to the most common bucket.
    pub dominant_share: f64,
    /// Share of neighboring pixel pairs whose luma differs noticeably.
    pub edge_density: f64,
    /// Share of pixels that are (nearly) grayscale.
    pub grayscale_share: f64,
    /// Share of pixels with alpha below 16.
    pub transparent_share: f64,
    /// Share of border pixels matching the average border color.
    pub border_share: f64,
    /// True when the border is a single near-uniform color.
    pub uniform_border: bool,
}

pub fn profile(image: &RgbaImage) -> ImageProfile {
    let (width, height) = (image.width, image.height);
    let pixels = width * height;
    // Sample at most ~120k pixels so huge uploads stay fast.
    let stride = (pixels / 120_000).max(1);
    let mut histogram = std::collections::HashMap::<u32, u32>::new();
    let mut sampled = 0u32;
    let mut grayscale = 0u32;
    let mut transparent = 0u32;
    for index in (0..pixels).step_by(stride) {
        let offset = index * 4;
        let (red, green, blue, alpha) = (
            image.data[offset],
            image.data[offset + 1],
            image.data[offset + 2],
            image.data[offset + 3],
        );
        sampled += 1;
        if alpha < 16 {
            transparent += 1;
            continue;
        }
        let max = red.max(green).max(blue) as i32;
        let min = red.min(green).min(blue) as i32;
        if max - min < 8 {
            grayscale += 1;
        }
        let key = ((red >> 3) as u32) << 10 | ((green >> 3) as u32) << 5 | (blue >> 3) as u32;
        *histogram.entry(key).or_default() += 1;
    }
    let visible = sampled.saturating_sub(transparent).max(1);
    let dominant = histogram.values().copied().max().unwrap_or(0);
    // Effective color complexity: buckets needed to cover 95% of the image.
    let mut counts: Vec<u32> = histogram.values().copied().collect();
    counts.sort_unstable_by(|a, b| b.cmp(a));
    let target = (visible as f64 * 0.95) as u32;
    let mut covered = 0u32;
    let mut color_buckets = 0usize;
    for count in counts {
        covered += count;
        color_buckets += 1;
        if covered >= target {
            break;
        }
    }

    let mut pairs = 0u32;
    let mut edges = 0u32;
    let step = ((width * height) / 40_000).max(1);
    let luma = |offset: usize| {
        (image.data[offset] as u32 * 299
            + image.data[offset + 1] as u32 * 587
            + image.data[offset + 2] as u32 * 114)
            / 1000
    };
    for index in (0..pixels).step_by(step) {
        let x = index % width;
        let y = index / width;
        if x + 1 < width {
            let here = luma(index * 4);
            let right = luma((index + 1) * 4);
            pairs += 1;
            if here.abs_diff(right) > 24 {
                edges += 1;
            }
        }
        if y + 1 < height {
            let here = luma(index * 4);
            let below = luma((index + width) * 4);
            pairs += 1;
            if here.abs_diff(below) > 24 {
                edges += 1;
            }
        }
    }

    // Border uniformity: compare every border pixel to the border average.
    let mut border_sum = [0u64; 3];
    let mut border_count = 0u64;
    let border = |index: usize, sum: &mut [u64; 3], count: &mut u64| {
        let offset = index * 4;
        for channel in 0..3 {
            *sum.get_mut(channel).unwrap() += image.data[offset + channel] as u64;
        }
        *count += 1;
    };
    for x in 0..width {
        border(x, &mut border_sum, &mut border_count);
        border((height - 1) * width + x, &mut border_sum, &mut border_count);
    }
    for y in 1..height.saturating_sub(1) {
        border(y * width, &mut border_sum, &mut border_count);
        border(y * width + width - 1, &mut border_sum, &mut border_count);
    }
    let average = border_sum.map(|value| value / border_count.max(1));
    let mut border_variance = 0f64;
    let mut border_matches = 0u64;
    for index in (0..pixels).filter(|index| {
        let (x, y) = (index % width, index / width);
        x == 0 || y == 0 || x + 1 == width || y + 1 == height
    }) {
        let offset = index * 4;
        let mut close = true;
        for channel in 0..3 {
            let delta = image.data[offset + channel] as f64 - average[channel] as f64;
            border_variance += delta.powi(2);
            if delta.abs() > 16.0 {
                close = false;
            }
        }
        if close {
            border_matches += 1;
        }
    }
    border_variance /= (border_count.max(1) * 3) as f64;

    let resolution =
        ((width.max(height).clamp(500, 900) as f64 / 100.0).round() as u32 * 100).clamp(500, 900);
    ImageProfile {
        resolution,
        distinct_color_buckets: histogram.len(),
        color_buckets,
        dominant_share: dominant as f64 / visible as f64,
        edge_density: edges as f64 / pairs.max(1) as f64,
        grayscale_share: grayscale as f64 / visible as f64,
        transparent_share: transparent as f64 / sampled.max(1) as f64,
        border_share: border_matches as f64 / border_count.max(1) as f64,
        uniform_border: border_variance.sqrt() < 12.0,
    }
}

/// Pick starting settings from the image itself (engine, gradient mode,
/// palette, smoothing, seam overlap, and background removal). Every knob stays
/// editable in the UI.
pub fn suggest_settings(image: &RgbaImage) -> Settings {
    let profile = profile(image);
    let mut settings = Settings {
        resolution: profile.resolution,
        ..Settings::default()
    };

    // 1. Pure smooth gradients: emit exact SVG linear/radial/mesh gradients.
    if profile.edge_density < 0.018
        && profile.dominant_share < 0.25
        && profile.transparent_share < 0.02
    {
        if let Some(gradient) = detect(image) {
            settings.cleanup = 0;
            settings.simplify = 10;
            settings.smoothing = 10;
            settings.remove_background = false;
            match gradient.kind {
                GradientKind::Linear { .. } => {
                    settings.gradient_mode = GradientMode::Linear;
                    settings.gradient_stops = 10;
                    settings.quantize_k = 10;
                }
                GradientKind::Radial { .. } => {
                    settings.gradient_mode = GradientMode::Radial;
                    settings.gradient_stops = 10;
                    settings.quantize_k = 10;
                }
                GradientKind::Mesh { .. } => {
                    settings.gradient_mode = GradientMode::Mesh;
                    settings.gradient_stops = 24;
                    settings.gradient_softness = 55;
                    settings.quantize_k = 24;
                }
            }
            return settings.clamped();
        }
    }

    // Require almost every visible pixel to be near-grayscale so colored logos
    // or posters sitting on a large white background never lose their color.
    let grayscale = profile.grayscale_share >= 0.96 && profile.color_buckets <= 64;
    let rich = profile.color_buckets > 200;

    if grayscale {
        // 2. Crisp B&W / line art / ink sketches.
        settings.monochrome = true;
        settings.tracer = Tracer::Potrace;
        settings.gradient_mode = GradientMode::Off;
        settings.seam_overlap = 0;
        settings.quantize_k = (profile.color_buckets as u16).clamp(2, 6);
        settings.smoothing = 8;
        settings.simplify = 10;
        settings.cleanup = 0;
    } else if rich {
        // 3. Rich color illustrations / photos / shaded metallic art.
        settings.tracer = Tracer::Vtracer;
        settings.gradient_mode = GradientMode::Off;
        settings.seam_overlap = 0;
        settings.quantize_k = if profile.color_buckets > 600 { 24 } else { 16 };
        settings.smoothing = 18;
        settings.simplify = 10;
        settings.cleanup = 1;
        settings.palette_mode = PaletteMode::Vivid;
        settings.region_gradients = profile.edge_density > 0.02 && profile.edge_density < 0.14;
    } else if profile.color_buckets <= 16 || profile.dominant_share > 0.4 {
        // 4. Flat logos, posters, and icons — keep crisp edges with zero bleed.
        settings.tracer = Tracer::Potrace;
        settings.gradient_mode = GradientMode::Off;
        settings.seam_overlap = 0;
        settings.quantize_k = (profile.color_buckets as u16).clamp(3, 12);
        settings.smoothing = 8;
        settings.simplify = 10;
        settings.cleanup = 1;
        settings.palette_mode = if profile.color_buckets >= 3 {
            PaletteMode::Vivid
        } else {
            PaletteMode::Balanced
        };
    } else {
        // 5. General multi-color artwork — close hairline seams with 1 px overlap.
        settings.tracer = Tracer::Potrace;
        settings.gradient_mode = GradientMode::Off;
        settings.seam_overlap = 1;
        settings.quantize_k = 10;
        settings.smoothing = 15;
        settings.simplify = 10;
    }

    // Only suggest dropping a background that is uniform and actually dominant;
    // busy photo borders should stay.
    if !rich
        && profile.transparent_share == 0.0
        && profile.uniform_border
        && profile.border_share >= 0.98
        && profile.dominant_share > 0.2
    {
        settings.remove_background = true;
    }
    settings.clamped()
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
    fn line_art_suggests_grayscale_and_low_color_count() {
        let img = image(160, 160, |x, y| {
            if x % 20 == 0 || y % 20 == 0 {
                [0, 0, 0, 255]
            } else {
                [255, 255, 255, 255]
            }
        });
        let settings = suggest_settings(&img);
        assert!(settings.monochrome);
        assert!(settings.quantize_k <= 6);
        assert_eq!(settings.simplify, 10);
    }

    #[test]
    fn profile_reports_all_palette_colors_not_only_the_common_95_percent() {
        let img = image(30, 10, |x, _| match x / 10 {
            0 => [0, 0, 0, 255],
            1 => [128, 128, 128, 255],
            _ => [255, 255, 255, 255],
        });

        assert_eq!(profile(&img).distinct_color_buckets, 3);
    }

    #[test]
    fn colored_logo_on_white_background_stays_in_color() {
        // 75% pure white background + 25% vivid red logo.
        let img = image(100, 100, |x, y| {
            if (25..75).contains(&x) && (25..75).contains(&y) {
                [220, 20, 20, 255]
            } else {
                [255, 255, 255, 255]
            }
        });
        let settings = suggest_settings(&img);
        assert!(
            !settings.monochrome,
            "colored logo on white background must not auto-enable grayscale"
        );
        assert!(
            settings.remove_background,
            "a fully opaque logo with a clean, dominant border background may enable removal"
        );
    }

    #[test]
    fn flat_color_suggests_a_small_palette() {
        let img = image(120, 120, |x, _| {
            if x < 60 {
                [220, 30, 30, 255]
            } else {
                [30, 30, 220, 255]
            }
        });
        let settings = suggest_settings(&img);
        assert!(!settings.monochrome);
        assert!(settings.quantize_k <= 12);
    }

    #[test]
    fn skips_transparent_pixels_when_profiling() {
        let img = image(4, 4, |x, y| {
            if x == 0 && y == 0 {
                [255, 255, 255, 0]
            } else {
                [10, 20, 30, 255]
            }
        });
        let settings = suggest_settings(&img);
        assert!(settings.quantize_k >= 3);
    }

    #[test]
    fn smooth_gradient_suggests_gradient_mode() {
        let img = image(80, 40, |x, _| {
            let v = (x * 255 / 79) as u8;
            [v, 40, 255 - v, 255]
        });
        let settings = suggest_settings(&img);
        assert_eq!(settings.gradient_mode, GradientMode::Linear);
        assert!(!settings.remove_background);
    }

    #[test]
    fn low_poly_fox_is_not_misclassified_as_a_gradient() {
        let bytes = include_bytes!("../../web/samples/photo/low-poly-fox.jpg");
        let decoded = image::load_from_memory(bytes)
            .expect("low-poly fox sample should decode")
            .to_rgba8();
        let image = RgbaImage::new(
            decoded.width() as usize,
            decoded.height() as usize,
            decoded.into_raw(),
        )
        .expect("decoded sample dimensions should match its pixels");

        let settings = suggest_settings(&image);
        assert_eq!(settings.gradient_mode, GradientMode::Off);
        assert_eq!(settings.tracer, Tracer::Potrace);
        assert!(settings.quantize_k >= 8);
    }

    #[test]
    fn a_mid_palette_image_gets_ten_colors() {
        let img = image(40, 40, |x, y| {
            let index = ((x + y * 40) % 30) as u8;
            [
                index.wrapping_mul(8),
                255u8.wrapping_sub(index.wrapping_mul(8)),
                index.wrapping_mul(37),
                255,
            ]
        });
        assert_eq!(suggest_settings(&img).quantize_k, 10);
    }

    #[test]
    fn noisy_image_suggests_more_colors_and_cleanup() {
        let mut seed = 7u32;
        let img = image(200, 200, |_, _| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            [
                (seed >> 24) as u8,
                (seed >> 16) as u8,
                (seed >> 8) as u8,
                255,
            ]
        });
        let settings = suggest_settings(&img);
        assert!(settings.quantize_k >= 16, "profile: {:?}", profile(&img));
        assert_eq!(settings.tracer, Tracer::Vtracer);
    }

    #[test]
    fn resolution_tracks_image_size() {
        let small = suggest_settings(&image(300, 200, |_, _| [1, 2, 3, 255]));
        let large = suggest_settings(&image(1600, 900, |_, _| [1, 2, 3, 255]));
        assert_eq!(small.resolution, 500);
        assert_eq!(large.resolution, 900);
    }

    #[test]
    fn background_removal_stays_off_for_nonuniform_or_transparent_borders() {
        let nonuniform = image(100, 100, |x, y| {
            if x == 0 || y == 0 || x == 99 || y == 99 {
                if (x + y) % 2 == 0 {
                    [245, 245, 245, 255]
                } else {
                    [180, 180, 180, 255]
                }
            } else {
                [40, 80, 180, 255]
            }
        });
        assert!(!suggest_settings(&nonuniform).remove_background);

        let transparent = image(100, 100, |x, y| {
            if x == 0 || y == 0 || x == 99 || y == 99 {
                [255, 255, 255, 0]
            } else if (25..75).contains(&x) && (25..75).contains(&y) {
                [230, 30, 30, 255]
            } else {
                [255, 255, 255, 255]
            }
        });
        assert!(!suggest_settings(&transparent).remove_background);
    }

    #[test]
    fn radial_and_mesh_gradients_drive_their_modes() {
        let radial = image(80, 80, |x, y| {
            let distance = ((x as f64 - 40.0).powi(2) + (y as f64 - 40.0).powi(2)).sqrt();
            let value = (255.0 - distance * 4.0).clamp(0.0, 255.0) as u8;
            [value, value / 2, 255 - value, 255]
        });
        assert_eq!(
            suggest_settings(&radial).gradient_mode,
            GradientMode::Radial
        );

        let mesh = image(64, 64, |x, y| {
            let u = x as f64 / 63.0;
            let v = y as f64 / 63.0;
            let r = ((1.0 - u) * (1.0 - v) * 90.0 + u * (1.0 - v) * 255.0 + u * v * 255.0) as u8;
            let g = ((1.0 - u) * v * 255.0 + u * v * 220.0) as u8;
            let b = ((1.0 - u) * (1.0 - v) * 255.0 + (1.0 - u) * v * 180.0) as u8;
            [r, g, b, 255]
        });
        assert_eq!(suggest_settings(&mesh).gradient_mode, GradientMode::Mesh);
    }

    #[test]
    fn flat_three_color_art_uses_vivid() {
        let img = image(90, 30, |x, _| {
            if x < 30 {
                [220, 30, 30, 255]
            } else if x < 60 {
                [30, 220, 30, 255]
            } else {
                [30, 30, 220, 255]
            }
        });
        assert_eq!(suggest_settings(&img).palette_mode, PaletteMode::Vivid);
    }
}
