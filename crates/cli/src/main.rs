use img2svg_core::{export, vectorize_bytes, ExportFormat, Settings};
use std::path::PathBuf;

fn usage() -> &'static str {
    "Usage: img2svg --input IMAGE --output FILE [--format FORMAT] [--settings FILE]\n\nFormats: svg, svgz, zip, pdf, eps, dxf, png, jpg, webp, tiff, avif, css, html\nSettings: optional JSON object using img2svg-core Settings field names."
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let mut input = None;
    let mut output = None;
    let mut format = None;
    let mut settings_path = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--help" | "-h" => {
                println!("{}", usage());
                return Ok(());
            }
            "--input" | "-i" => input = args.next().map(PathBuf::from),
            "--output" | "-o" => output = args.next().map(PathBuf::from),
            "--format" | "-f" => format = args.next(),
            "--settings" => settings_path = args.next().map(PathBuf::from),
            _ => return Err(format!("Unknown argument: {arg}\n{}", usage()).into()),
        }
    }
    let input = input.ok_or_else(|| format!("Missing --input.\n{}", usage()))?;
    let output = output.ok_or_else(|| format!("Missing --output.\n{}", usage()))?;
    let format = ExportFormat::parse(format.as_deref().unwrap_or_else(|| {
        output
            .extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or("svg")
    }))?;
    let settings = match settings_path {
        Some(path) => serde_json::from_slice::<Settings>(&std::fs::read(path)?)?.clamped(),
        None => Settings::default(),
    };
    let bytes = std::fs::read(&input)?;
    let traced = vectorize_bytes(&bytes, &settings)?;
    std::fs::write(&output, export(&traced.svg, format, 1)?)?;
    eprintln!(
        "Wrote {}x{} SVG ({} paths) to {}",
        traced.width,
        traced.height,
        traced.path_count,
        output.display()
    );
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("img2svg: {error}");
        std::process::exit(2);
    }
}
