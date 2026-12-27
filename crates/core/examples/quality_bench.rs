use img2svg_core::{decode, raster::rasterize, vectorize, Quantizer, Settings};
use serde::Deserialize;
use std::{fs, path::PathBuf};

#[derive(Deserialize)]
struct Sample {
    id: String,
    file: String,
    #[serde(default)]
    settings: Settings,
}

fn composite_white(image: &img2svg_core::RgbaImage) -> Vec<u8> {
    image
        .data
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| {
            let a = p[3] as u16;
            p[..3]
                .iter()
                .map(move |c| ((*c as u16 * a + 255 * (255 - a)) / 255) as u8)
        })
        .collect()
}

fn psnr(a: &[u8], b: &[u8]) -> f64 {
    let mse = a
        .iter()
        .zip(b)
        .map(|(x, y)| {
            let delta = *x as f64 - *y as f64;
            delta * delta
        })
        .sum::<f64>()
        / a.len() as f64;
    if mse == 0.0 {
        f64::INFINITY
    } else {
        10.0 * (255.0 * 255.0 / mse).log10()
    }
}

/// Global SSIM over RGB samples. Kept dependency-free for a reproducible CLI baseline.
fn ssim(a: &[u8], b: &[u8]) -> f64 {
    let n = a.len() as f64;
    let mean_a = a.iter().map(|v| *v as f64).sum::<f64>() / n;
    let mean_b = b.iter().map(|v| *v as f64).sum::<f64>() / n;
    let (var_a, var_b, covariance) = a.iter().zip(b).fold((0.0, 0.0, 0.0), |acc, (x, y)| {
        let x = *x as f64 - mean_a;
        let y = *y as f64 - mean_b;
        (acc.0 + x * x, acc.1 + y * y, acc.2 + x * y)
    });
    let var_a = var_a / n;
    let var_b = var_b / n;
    let covariance = covariance / n;
    let c1 = (0.01 * 255.0_f64).powi(2);
    let c2 = (0.03 * 255.0_f64).powi(2);
    ((2.0 * mean_a * mean_b + c1) * (2.0 * covariance + c2))
        / ((mean_a.powi(2) + mean_b.powi(2) + c1) * (var_a + var_b + c2))
}

/// Fraction of 16x16 tiles whose mean absolute RGB error exceeds 24/255.
/// This catches localized missing-detail regressions that global scores can hide.
fn high_error_tile_fraction(a: &[u8], b: &[u8], width: usize, height: usize) -> f64 {
    let mut bad = 0usize;
    let mut total = 0usize;
    for y0 in (0..height).step_by(16) {
        for x0 in (0..width).step_by(16) {
            let mut error = 0u64;
            let mut samples = 0u64;
            for y in y0..(y0 + 16).min(height) {
                for x in x0..(x0 + 16).min(width) {
                    let offset = (y * width + x) * 3;
                    for channel in 0..3 {
                        error += a[offset + channel].abs_diff(b[offset + channel]) as u64;
                        samples += 1;
                    }
                }
            }
            bad += usize::from(error as f64 / samples as f64 > 24.0);
            total += 1;
        }
    }
    bad as f64 / total.max(1) as f64
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let sample_root = PathBuf::from(
        args.next()
            .unwrap_or_else(|| "crates/web/samples".to_owned()),
    );
    let quantizer = match args.next().as_deref().unwrap_or("histogram") {
        "histogram" => Quantizer::Histogram,
        "kmeans" => Quantizer::Kmeans,
        "oklab" => Quantizer::Oklab,
        value => return Err(format!("unknown quantizer: {value}").into()),
    };
    let recover_checkerboard = match args.next().as_deref() {
        None => false,
        Some("--recover-checkerboard") => true,
        Some(value) => return Err(format!("unknown benchmark option: {value}").into()),
    };
    let manifest: Vec<Sample> =
        serde_json::from_str(include_str!("../../web/samples/manifest.json"))?;
    println!("sample,engine,quantizer,width,height,source_bytes,paths,svg_bytes,psnr_db,ssim,high_error_tile_fraction");
    let mut failures = 0usize;
    for sample in manifest {
        let result = (|| -> img2svg_core::Result<_> {
            let bytes = fs::read(sample_root.join(&sample.file))?;
            let source = decode(&bytes)?;
            let mut settings = sample.settings.clone();
            settings.quantizer = quantizer;
            settings.recover_checkerboard = recover_checkerboard;
            let traced = vectorize(source.clone(), &settings)?;
            let rendered = rasterize(&traced.svg, 1)?;
            let source =
                image::RgbaImage::from_raw(source.width as u32, source.height as u32, source.data)
                    .ok_or_else(|| img2svg_core::Error::InvalidDimensions)?;
            let reference = image::imageops::resize(
                &source,
                rendered.width as u32,
                rendered.height as u32,
                image::imageops::FilterType::Lanczos3,
            );
            let reference = composite_white(&img2svg_core::RgbaImage::from_buffer(reference));
            let rendered = composite_white(&rendered);
            let width = traced.width as usize;
            let height = traced.height as usize;
            Ok((
                traced,
                bytes.len(),
                psnr(&reference, &rendered),
                ssim(&reference, &rendered),
                high_error_tile_fraction(&reference, &rendered, width, height),
            ))
        })();
        match result {
            Ok((traced, source_bytes, psnr, ssim, local_error)) => println!(
                "{},vtracer,{},{},{},{},{},{},{:.3},{:.5},{:.5}",
                sample.id,
                match quantizer {
                    Quantizer::Histogram => "histogram",
                    Quantizer::Kmeans => "kmeans",
                    Quantizer::Oklab => "oklab",
                },
                traced.width,
                traced.height,
                source_bytes,
                traced.path_count,
                traced.svg.len(),
                psnr,
                ssim,
                local_error
            ),
            Err(error) => {
                failures += 1;
                eprintln!("{}: {error}", sample.id);
            }
        }
    }
    if failures > 0 {
        return Err(format!("{failures} sample(s) failed to benchmark").into());
    }
    Ok(())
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
