use img2svg_core::edit::unique_fills;
use img2svg_core::export::decode_svg_or_svgz;
use img2svg_core::svg::{compact_adjacent_fills, map_path_fills, parse_color};
use img2svg_core::{export, vectorize_bytes, ExportFormat, Settings};
use std::path::PathBuf;

fn usage() -> &'static str {
    "Usage: img2svg --input FILE --output FILE [--format FORMAT] [--settings FILE] [--scale N]\n\
     \x20              [--remove-color #RRGGBB]... [--merge-color #FROM=#TO]... [--list-colors]\n\
     \x20      img2svg --version\n\n\
     Input: raster image (PNG, JPG, WEBP, GIF, TIFF, AVIF, BMP) or existing SVG/SVGZ to edit.\n\
     Formats: svg, svgz, zip, pdf, eps, dxf, png, jpg, webp, tiff, avif, css, html\n\
     Settings: optional JSON object using img2svg-core Settings field names."
}

fn is_svg_path(path: &std::path::Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.eq_ignore_ascii_case("svg") || ext.eq_ignore_ascii_case("svgz"))
        .unwrap_or(false)
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let mut input = None;
    let mut output = None;
    let mut format = None;
    let mut settings_path = None;
    let mut scale: u32 = 1;
    let mut remove_colors: Vec<[u8; 3]> = Vec::new();
    let mut merge_colors: Vec<([u8; 3], [u8; 3])> = Vec::new();
    let mut list_colors = false;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--help" | "-h" => {
                println!("{}", usage());
                return Ok(());
            }
            "--version" | "-V" => {
                println!("img2svg {}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            "--input" | "-i" => input = args.next().map(PathBuf::from),
            "--output" | "-o" => output = args.next().map(PathBuf::from),
            "--format" | "-f" => format = args.next(),
            "--settings" => settings_path = args.next().map(PathBuf::from),
            "--scale" => {
                let raw = args.next().ok_or("Missing value for --scale")?;
                scale = raw.parse::<u32>()?.clamp(1, 8);
            }
            "--remove-color" => {
                let raw = args.next().ok_or("Missing value for --remove-color")?;
                let color = parse_color(&raw)
                    .ok_or_else(|| format!("Invalid hex color for --remove-color: {raw}"))?;
                remove_colors.push(color);
            }
            "--merge-color" => {
                let raw = args.next().ok_or("Missing value for --merge-color")?;
                let (from_s, to_s) = raw
                    .split_once('=')
                    .ok_or_else(|| format!("Expected #FROM=#TO for --merge-color, got: {raw}"))?;
                let from = parse_color(from_s)
                    .ok_or_else(|| format!("Invalid source color in --merge-color: {from_s}"))?;
                let to = parse_color(to_s)
                    .ok_or_else(|| format!("Invalid target color in --merge-color: {to_s}"))?;
                merge_colors.push((from, to));
            }
            "--list-colors" => list_colors = true,
            _ => return Err(format!("Unknown argument: {arg}\n{}", usage()).into()),
        }
    }
    let input = input.ok_or_else(|| format!("Missing --input.\n{}", usage()))?;
    let bytes = std::fs::read(&input)?;
    let (mut svg, summary) = if is_svg_path(&input) {
        let decoded = decode_svg_or_svgz(&bytes)?;
        let count = unique_fills(&decoded).len();
        (decoded, format!("Wrote edited SVG ({count} colors)"))
    } else {
        let settings = match settings_path {
            Some(path) => serde_json::from_slice::<Settings>(&std::fs::read(path)?)?.clamped(),
            None => Settings::default(),
        };
        let traced = vectorize_bytes(&bytes, &settings)?;
        (
            traced.svg,
            format!(
                "Wrote {}x{} SVG ({} paths)",
                traced.width, traced.height, traced.path_count
            ),
        )
    };
    for color in &remove_colors {
        svg = map_path_fills(&svg, |c| if c == *color { None } else { Some(c) });
    }
    for &(from, to) in &merge_colors {
        if from != to {
            svg = map_path_fills(&svg, |c| if c == from { Some(to) } else { Some(c) });
        }
    }
    if !remove_colors.is_empty() || !merge_colors.is_empty() {
        svg = compact_adjacent_fills(&svg);
    }
    if list_colors {
        for c in unique_fills(&svg) {
            println!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]);
        }
        return Ok(());
    }
    let output = output.ok_or_else(|| format!("Missing --output.\n{}", usage()))?;
    let format = ExportFormat::parse(format.as_deref().unwrap_or_else(|| {
        output
            .extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or("svg")
    }))?;
    std::fs::write(&output, export(&svg, format, scale)?)?;
    eprintln!("{summary} to {}", output.display());
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("img2svg: {error}");
        std::process::exit(2);
    }
}
