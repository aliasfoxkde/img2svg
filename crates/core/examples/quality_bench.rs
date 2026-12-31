use img2svg_core::{
    decode,
    quality::{composite_white, high_error_tile_fraction, psnr, ssim},
    raster::rasterize,
    vectorize, Quantizer, Settings,
};
use serde::Deserialize;
use std::time::Instant;
use std::{fs, path::PathBuf};

#[derive(Deserialize)]
struct Sample {
    id: String,
    file: String,
    #[serde(default)]
    settings: Settings,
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
    println!("sample,engine,quantizer,width,height,source_bytes,paths,svg_bytes,decode_ms,trace_ms,raster_ms,psnr_db,ssim,high_error_tile_fraction");
    let mut failures = 0usize;
    for sample in manifest {
        let result = (|| -> img2svg_core::Result<_> {
            let bytes = fs::read(sample_root.join(&sample.file))?;
            let decode_started = Instant::now();
            let source = decode(&bytes)?;
            let decode_ms = decode_started.elapsed().as_secs_f64() * 1000.0;
            let mut settings = sample.settings.clone();
            settings.quantizer = quantizer;
            settings.recover_checkerboard = recover_checkerboard;
            let trace_started = Instant::now();
            let traced = vectorize(source.clone(), &settings)?;
            let trace_ms = trace_started.elapsed().as_secs_f64() * 1000.0;
            let raster_started = Instant::now();
            let rendered = rasterize(&traced.svg, 1)?;
            let raster_ms = raster_started.elapsed().as_secs_f64() * 1000.0;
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
                decode_ms,
                trace_ms,
                raster_ms,
                psnr(&reference, &rendered),
                ssim(&reference, &rendered),
                high_error_tile_fraction(&reference, &rendered, width, height),
            ))
        })();
        match result {
            Ok((traced, source_bytes, decode_ms, trace_ms, raster_ms, psnr, ssim, local_error)) => {
                println!(
                    "{},vtracer,{},{},{},{},{},{},{:.2},{:.2},{:.2},{:.3},{:.5},{:.5}",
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
                    decode_ms,
                    trace_ms,
                    raster_ms,
                    psnr,
                    ssim,
                    local_error
                )
            }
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
