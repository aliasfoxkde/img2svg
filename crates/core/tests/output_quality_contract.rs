use img2svg_core::{
    quality::{composite_white, high_error_tile_fraction, psnr, ssim},
    raster::rasterize,
    vectorize_bytes, Quantizer, RgbaImage, Settings,
};
use std::path::PathBuf;

struct Baseline {
    width: u32,
    height: u32,
    paths: usize,
    svg_bytes: usize,
    psnr: f64,
    ssim: f64,
    high_error_tile_fraction: f64,
}

fn recorded_baseline() -> Vec<(&'static str, Baseline)> {
    include_str!("../../../docs/benchmarks/quality-baseline-v0.5.1.csv")
        .lines()
        .skip(1)
        .map(|line| {
            let fields: Vec<_> = line.split(',').collect();
            assert_eq!(fields.len(), 8, "baseline row shape changed: {line}");
            (
                fields[0],
                Baseline {
                    width: fields[1].parse().expect("baseline width"),
                    height: fields[2].parse().expect("baseline height"),
                    paths: fields[3].parse().expect("baseline path count"),
                    svg_bytes: fields[4].parse().expect("baseline SVG size"),
                    psnr: fields[5].parse().expect("baseline PSNR"),
                    ssim: fields[6].parse().expect("baseline SSIM"),
                    high_error_tile_fraction: fields[7]
                        .parse()
                        .expect("baseline local error fraction"),
                },
            )
        })
        .collect()
}

#[test]
fn histogram_trace_geometry_and_artifact_size_match_all_26_recorded_samples() {
    let manifest: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../../web/samples/manifest.json"))
            .expect("parse shipped sample manifest");
    let baseline = recorded_baseline();
    assert_eq!(
        manifest.len(),
        26,
        "sample corpus changed; review its baseline"
    );
    assert_eq!(
        baseline.len(),
        manifest.len(),
        "baseline and corpus must align"
    );

    let sample_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../web/samples");
    for sample in manifest {
        let id = sample["id"].as_str().expect("sample id");
        let file = sample["file"].as_str().expect("sample path");
        let expected = baseline
            .iter()
            .find(|(baseline_id, _)| *baseline_id == id)
            .map(|(_, value)| value)
            .unwrap_or_else(|| panic!("{id} is missing from the recorded baseline"));
        let bytes = std::fs::read(sample_root.join(file)).expect("read licensed sample fixture");
        let mut settings: Settings =
            serde_json::from_value(sample.get("settings").cloned().unwrap_or_default())
                .expect("decode sample settings");
        settings.quantizer = Quantizer::Histogram;
        settings.recover_checkerboard = false;

        let traced = vectorize_bytes(&bytes, &settings)
            .unwrap_or_else(|error| panic!("{id} failed to trace: {error}"));
        assert_eq!(traced.width, expected.width, "{id} output width changed");
        assert_eq!(traced.height, expected.height, "{id} output height changed");
        assert_eq!(traced.path_count, expected.paths, "{id} geometry changed");
        assert_eq!(
            traced.svg.len(),
            expected.svg_bytes,
            "{id} SVG size changed"
        );
        assert!(traced.svg.starts_with("<svg"), "{id} is not SVG");
        assert!(traced.svg.ends_with("</svg>"), "{id} SVG is not closed");

        let rendered = rasterize(&traced.svg, 1).unwrap_or_else(|error| panic!("{id}: {error}"));
        let source = img2svg_core::decode(&bytes).expect("baseline sample decodes");
        let source =
            image::RgbaImage::from_raw(source.width as u32, source.height as u32, source.data)
                .expect("source dimensions match pixels");
        let reference = image::imageops::resize(
            &source,
            rendered.width as u32,
            rendered.height as u32,
            image::imageops::FilterType::Lanczos3,
        );
        let reference = composite_white(&RgbaImage::from_buffer(reference));
        let output = composite_white(&rendered);
        let actual_psnr = psnr(&reference, &output);
        let actual_ssim = ssim(&reference, &output);
        let local_error = high_error_tile_fraction(
            &reference,
            &output,
            rendered.width as usize,
            rendered.height as usize,
        );
        assert!(
            actual_psnr + 0.002 >= expected.psnr,
            "{id} PSNR regressed: {actual_psnr} < {}",
            expected.psnr
        );
        assert!(
            actual_ssim + 0.00002 >= expected.ssim,
            "{id} SSIM regressed: {actual_ssim} < {}",
            expected.ssim
        );
        assert!(
            local_error <= expected.high_error_tile_fraction + 0.00002,
            "{id} local error regressed: {local_error} > {}",
            expected.high_error_tile_fraction
        );
    }
}
