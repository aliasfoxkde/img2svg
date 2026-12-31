use crate::RgbaImage;

/// Composite an RGBA raster over white for a stable fidelity comparison.
pub fn composite_white(image: &RgbaImage) -> Vec<u8> {
    image
        .data
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|pixel| {
            let alpha = pixel[3] as u16;
            pixel[..3]
                .iter()
                .map(move |channel| ((*channel as u16 * alpha + 255 * (255 - alpha)) / 255) as u8)
        })
        .collect()
}

/// Peak signal-to-noise ratio in decibels for equally sized RGB buffers.
pub fn psnr(reference: &[u8], output: &[u8]) -> f64 {
    let mse = reference
        .iter()
        .zip(output)
        .map(|(left, right)| {
            let delta = *left as f64 - *right as f64;
            delta * delta
        })
        .sum::<f64>()
        / reference.len() as f64;
    if mse == 0.0 {
        f64::INFINITY
    } else {
        10.0 * (255.0 * 255.0 / mse).log10()
    }
}

/// Global SSIM over RGB samples, computed without an extra dependency.
pub fn ssim(reference: &[u8], output: &[u8]) -> f64 {
    let count = reference.len() as f64;
    let mean_reference = reference.iter().map(|value| *value as f64).sum::<f64>() / count;
    let mean_output = output.iter().map(|value| *value as f64).sum::<f64>() / count;
    let (variance_reference, variance_output, covariance) =
        reference
            .iter()
            .zip(output)
            .fold((0.0, 0.0, 0.0), |accumulator, (left, right)| {
                let left = *left as f64 - mean_reference;
                let right = *right as f64 - mean_output;
                (
                    accumulator.0 + left * left,
                    accumulator.1 + right * right,
                    accumulator.2 + left * right,
                )
            });
    let variance_reference = variance_reference / count;
    let variance_output = variance_output / count;
    let covariance = covariance / count;
    let c1 = (0.01 * 255.0_f64).powi(2);
    let c2 = (0.03 * 255.0_f64).powi(2);
    ((2.0 * mean_reference * mean_output + c1) * (2.0 * covariance + c2))
        / ((mean_reference.powi(2) + mean_output.powi(2) + c1)
            * (variance_reference + variance_output + c2))
}

/// Fraction of 16×16 tiles with mean absolute RGB error above 24/255.
pub fn high_error_tile_fraction(
    reference: &[u8],
    output: &[u8],
    width: usize,
    height: usize,
) -> f64 {
    let mut bad_tiles = 0usize;
    let mut total_tiles = 0usize;
    for y0 in (0..height).step_by(16) {
        for x0 in (0..width).step_by(16) {
            let mut error = 0u64;
            let mut samples = 0u64;
            for y in y0..(y0 + 16).min(height) {
                for x in x0..(x0 + 16).min(width) {
                    let offset = (y * width + x) * 3;
                    for channel in 0..3 {
                        error +=
                            reference[offset + channel].abs_diff(output[offset + channel]) as u64;
                        samples += 1;
                    }
                }
            }
            bad_tiles += usize::from(error as f64 / samples as f64 > 24.0);
            total_tiles += 1;
        }
    }
    bad_tiles as f64 / total_tiles.max(1) as f64
}

#[cfg(test)]
mod tests {
    use super::{high_error_tile_fraction, psnr, ssim};

    #[test]
    fn identical_images_have_perfect_scores_and_no_bad_tiles() {
        let pixels = vec![0, 32, 128, 255, 255, 0, 48, 16, 192, 64, 96, 224];
        assert!(psnr(&pixels, &pixels).is_infinite());
        assert!((ssim(&pixels, &pixels) - 1.0).abs() < f64::EPSILON);
        assert_eq!(high_error_tile_fraction(&pixels, &pixels, 2, 2), 0.0);
    }
}
