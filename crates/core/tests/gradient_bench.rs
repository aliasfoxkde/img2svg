use img2svg_core::gradient::{detect_with_options, GradientKind, GradientOptions};
use img2svg_core::raster::rasterize;
use img2svg_core::settings::GradientMode;
use img2svg_core::{decode, prepare, Settings};

fn rmse(a: &[u8], b: &[u8]) -> f64 {
    let mut sum = 0.0f64;
    let pixels = (a.len().min(b.len())) / 4;
    for i in 0..pixels {
        let o = i * 4;
        for c in 0..3 {
            let d = a[o + c] as f64 - b[o + c] as f64;
            sum += d * d;
        }
    }
    (sum / (pixels.max(1) * 3) as f64).sqrt()
}

#[test]
#[ignore]
fn benchmark_all_gradient_samples() {
    let dir = std::path::Path::new("../../samples/gradients");
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .is_some_and(|ext| ext == "jpg" || ext == "png")
        })
        .collect();
    entries.sort();

    println!(
        "{:<28} {:>9} {:>10} {:>8} {:>8} {:>10}",
        "FILE", "DIM", "AUTO_KIND", "SVG_B", "RMSE_A", "RMSE_M24"
    );
    for path in entries {
        let bytes = std::fs::read(&path).unwrap();
        let img = decode(&bytes).unwrap();
        let settings = Settings {
            resolution: 320,
            quantize_k: 16,
            gradient_mode: GradientMode::Auto,
            gradient_stops: 16,
            gradient_softness: 55,
            ..Settings::default()
        };
        let prep = prepare(img, &settings).unwrap();
        let (w, h) = (prep.image.width, prep.image.height);
        let orig = decode(&bytes).unwrap();
        let small = img2svg_core::preprocess::prepare(
            orig.clone(),
            &Settings {
                resolution: 320,
                quantize_k: 256,
                gradient_mode: GradientMode::Off,
                ..Settings::default()
            },
        )
        .unwrap();
        let auto_grad = detect_with_options(
            &small.image,
            GradientOptions {
                mode: GradientMode::Auto,
                stops: 16,
                angle_deg: None,
                softness: 55,
                complexity: 0,
            },
        );
        let (auto_kind, svg_b, rmse_a) = match auto_grad {
            Some(g) => {
                let kind = match g.kind {
                    GradientKind::Linear { .. } => "Linear",
                    GradientKind::Radial { .. } => "Radial",
                    GradientKind::Mesh { .. } => "Mesh",
                };
                let svg = g.to_svg(w as u32, h as u32);
                let rendered = rasterize(&svg, 1).unwrap();
                let err = rmse(&small.image.data, &rendered.data);
                (kind, svg.len(), err)
            }
            None => ("NONE", 0, f64::NAN),
        };
        let mesh24 = detect_with_options(
            &small.image,
            GradientOptions {
                mode: GradientMode::Mesh,
                stops: 24,
                angle_deg: None,
                softness: 55,
                complexity: 0,
            },
        )
        .unwrap();
        let mesh_svg = mesh24.to_svg(w as u32, h as u32);
        let mesh_rendered = rasterize(&mesh_svg, 1).unwrap();
        let rmse_m24 = rmse(&small.image.data, &mesh_rendered.data);
        println!(
            "{:<28} {:>4}x{:<4} {:>10} {:>8} {:>8.2} {:>10.2}",
            path.file_name().unwrap().to_string_lossy(),
            w,
            h,
            auto_kind,
            svg_b,
            rmse_a,
            rmse_m24
        );
    }
}
