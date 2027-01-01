use crate::error::{Error, Result};
use crate::raster;
use crate::svg::{collect_paths, dimensions, format_number, parse_path, Segment};
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use std::io::{Read, Write};

const MAX_IMPORTED_SVG_BYTES: usize = 32 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportFormat {
    Svg,
    Svgz,
    Zip,
    Pdf,
    Eps,
    Dxf,
    Png,
    Jpg,
    Webp,
    Tiff,
    Avif,
    Css,
    Html,
}

impl ExportFormat {
    pub fn parse(value: &str) -> Result<Self> {
        let value = value.trim().trim_start_matches('.').to_ascii_lowercase();
        Ok(match value.as_str() {
            "svg" => Self::Svg,
            "svgz" => Self::Svgz,
            "zip" => Self::Zip,
            "pdf" => Self::Pdf,
            "eps" => Self::Eps,
            "dxf" => Self::Dxf,
            "png" => Self::Png,
            "jpg" | "jpeg" => Self::Jpg,
            "webp" => Self::Webp,
            "tiff" | "tif" => Self::Tiff,
            "avif" => Self::Avif,
            "css" => Self::Css,
            "html" | "htm" => Self::Html,
            _ => return Err(Error::UnsupportedFormat(value)),
        })
    }

    pub fn extension(self) -> &'static str {
        match self {
            Self::Svg => "svg",
            Self::Svgz => "svgz",
            Self::Zip => "zip",
            Self::Pdf => "pdf",
            Self::Eps => "eps",
            Self::Dxf => "dxf",
            Self::Png => "png",
            Self::Jpg => "jpg",
            Self::Webp => "webp",
            Self::Tiff => "tiff",
            Self::Avif => "avif",
            Self::Css => "css",
            Self::Html => "html",
        }
    }

    pub fn mime(self) -> &'static str {
        match self {
            Self::Svg | Self::Svgz => "image/svg+xml",
            Self::Zip => "application/zip",
            Self::Pdf => "application/pdf",
            Self::Eps => "application/postscript",
            Self::Dxf => "application/dxf",
            Self::Png => "image/png",
            Self::Jpg => "image/jpeg",
            Self::Webp => "image/webp",
            Self::Tiff => "image/tiff",
            Self::Avif => "image/avif",
            Self::Css => "text/css",
            Self::Html => "text/html",
        }
    }
}

/// Strip internal `data-*` metadata attributes and collapse inter-tag
/// whitespace for smaller SVG/SVGZ downloads.
pub fn minify_svg(svg: &str) -> String {
    let mut out = String::with_capacity(svg.len());
    let mut rest = svg;
    while let Some(open) = rest.find('<') {
        let between = &rest[..open];
        if between.bytes().any(|b| !b.is_ascii_whitespace()) {
            out.push_str(between.trim());
        }
        rest = &rest[open..];
        let Some(close) = rest.find('>') else {
            out.push_str(rest);
            return out;
        };
        let tag = &rest[..=close];
        if tag.starts_with("<svg") {
            out.push_str(&strip_data_attributes(tag));
        } else {
            out.push_str(tag);
        }
        rest = &rest[close + 1..];
    }
    if rest.bytes().any(|b| !b.is_ascii_whitespace()) {
        out.push_str(rest.trim());
    }
    out
}

fn strip_data_attributes(tag: &str) -> String {
    let mut result = String::with_capacity(tag.len());
    let mut rest = tag;
    while let Some(start) = rest.find(" data-") {
        result.push_str(&rest[..start]);
        let after_name = &rest[start + 1..];
        let Some(eq) = after_name.find('=') else {
            rest = &rest[start + 1..];
            continue;
        };
        let after_eq = &after_name[eq + 1..];
        let Some(quote_char) = after_eq.chars().next().filter(|c| *c == '"' || *c == '\'') else {
            rest = &rest[start + 1..];
            continue;
        };
        let body = &after_eq[1..];
        if let Some(end_quote) = body.find(quote_char) {
            rest = &body[end_quote + 1..];
        } else {
            result.push_str(&rest[start..]);
            return result;
        }
    }
    result.push_str(rest);
    result
}

fn write_zip(svg: &str) -> Result<Vec<u8>> {
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    writer.start_file("output.svg", options)?;
    writer.write_all(svg.as_bytes())?;
    writer.start_file("preview.svg", options)?;
    writer.write_all(svg.as_bytes())?;
    Ok(writer.finish()?.into_inner())
}

fn write_svgz(svg: &str) -> Result<Vec<u8>> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(svg.as_bytes())?;
    Ok(encoder.finish()?)
}

/// Decodes a plain `.svg` or gzip-compressed `.svgz` payload into an SVG document string.
pub fn decode_svg_or_svgz(bytes: &[u8]) -> Result<String> {
    if bytes.is_empty() {
        return Err(Error::Decode("empty SVG/SVGZ file".into()));
    }
    let raw = if bytes.len() >= 2 && bytes[0] == 0x1f && bytes[1] == 0x8b {
        let mut decoder = GzDecoder::new(bytes).take((MAX_IMPORTED_SVG_BYTES + 1) as u64);
        let mut out = Vec::new();
        decoder
            .read_to_end(&mut out)
            .map_err(|err| Error::Decode(format!("invalid SVGZ gzip stream: {err}")))?;
        if out.len() > MAX_IMPORTED_SVG_BYTES {
            return Err(Error::Decode(
                "decompressed SVGZ exceeds 32 MiB limit".into(),
            ));
        }
        out
    } else {
        if bytes.len() > MAX_IMPORTED_SVG_BYTES {
            return Err(Error::Decode("SVG exceeds 32 MiB limit".into()));
        }
        bytes.to_vec()
    };
    let text = String::from_utf8(raw)
        .map_err(|_| Error::Decode("SVG content is not valid UTF-8".into()))?;
    let trimmed = text.trim_start_matches('\u{feff}').trim();
    if !trimmed.to_ascii_lowercase().contains("<svg") {
        return Err(Error::Decode(
            "file does not contain an <svg> document".into(),
        ));
    }
    Ok(text)
}

fn strip_hidden_paths(svg: &str) -> String {
    let mut out = String::with_capacity(svg.len());
    let mut rest = svg;
    while let Some(start) = rest.find("<path") {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let end = rest.find('>').map(|at| at + 1).unwrap_or(rest.len());
        let tag = &rest[..end];
        let hidden = crate::svg::attributes(tag).iter().any(|(key, value)| {
            (*key == "display" && value.eq_ignore_ascii_case("none"))
                || (*key == "visibility" && value.eq_ignore_ascii_case("hidden"))
        });
        if !hidden {
            out.push_str(tag);
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

fn write_pdf(svg: &str) -> Result<Vec<u8>> {
    let (width, height) = dimensions(svg);
    let visible = strip_hidden_paths(svg);
    let mut content = String::from("q\n");
    for path in collect_paths(&visible) {
        let [red, green, blue] = path.fill;
        content.push_str(&format!(
            "{} {} {} rg\n",
            format_number(red as f64 / 255.0),
            format_number(green as f64 / 255.0),
            format_number(blue as f64 / 255.0)
        ));
        for segment in parse_path(&path.d)? {
            match segment {
                Segment::Move { x, y } => {
                    content.push_str(&format!(
                        "{} {} m\n",
                        format_number(x),
                        format_number(height - y)
                    ));
                }
                Segment::Line { x, y } => {
                    content.push_str(&format!(
                        "{} {} l\n",
                        format_number(x),
                        format_number(height - y)
                    ));
                }
                Segment::Cubic {
                    x1,
                    y1,
                    x2,
                    y2,
                    x,
                    y,
                } => {
                    content.push_str(&format!(
                        "{} {} {} {} {} {} c\n",
                        format_number(x1),
                        format_number(height - y1),
                        format_number(x2),
                        format_number(height - y2),
                        format_number(x),
                        format_number(height - y)
                    ));
                }
                Segment::Close => content.push_str("h\n"),
            }
        }
        content.push_str("f\n");
    }
    content.push_str("Q\n");

    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Resources << >> /Contents 4 0 R >>",
            format_number(width),
            format_number(height)
        ),
        format!(
            "<< /Length {} >>\nstream\n{}endstream",
            content.len(),
            content
        ),
    ];

    let mut out = String::from("%PDF-1.4\n%\u{00e2}\u{00e3}\u{00cf}\u{00d3}\n");
    let mut offsets = Vec::with_capacity(objects.len());
    for (index, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.push_str(&format!("{} 0 obj\n{}\nendobj\n", index + 1, object));
    }
    let xref = out.len();
    out.push_str(&format!(
        "xref\n0 {}\n0000000000 65535 f \n",
        objects.len() + 1
    ));
    for offset in offsets {
        out.push_str(&format!("{offset:010} 00000 n \n"));
    }
    out.push_str(&format!(
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{}\n%%EOF\n",
        objects.len() + 1,
        xref
    ));
    Ok(out.into_bytes())
}

fn write_eps(svg: &str) -> Result<Vec<u8>> {
    let (width, height) = dimensions(svg);
    let mut lines = vec![
        "%!PS-Adobe-3.0 EPSF-3.0".to_string(),
        format!(
            "%%BoundingBox: 0 0 {} {}",
            width.ceil() as i64,
            height.ceil() as i64
        ),
        "1 setlinejoin 1 setlinecap".to_string(),
    ];
    let visible = strip_hidden_paths(svg);
    for path in collect_paths(&visible) {
        let [red, green, blue] = path.fill;
        lines.push(format!(
            "{} {} {} setrgbcolor",
            format_number(red as f64 / 255.0),
            format_number(green as f64 / 255.0),
            format_number(blue as f64 / 255.0)
        ));
        lines.push("newpath".into());
        for segment in parse_path(&path.d)? {
            match segment {
                Segment::Move { x, y } => lines.push(format!(
                    "{} {} moveto",
                    format_number(x),
                    format_number(height - y)
                )),
                Segment::Line { x, y } => lines.push(format!(
                    "{} {} lineto",
                    format_number(x),
                    format_number(height - y)
                )),
                Segment::Cubic {
                    x1,
                    y1,
                    x2,
                    y2,
                    x,
                    y,
                } => lines.push(format!(
                    "{} {} {} {} {} {} curveto",
                    format_number(x1),
                    format_number(height - y1),
                    format_number(x2),
                    format_number(height - y2),
                    format_number(x),
                    format_number(height - y)
                )),
                Segment::Close => lines.push("closepath".into()),
            }
        }
        lines.push("fill".into());
    }
    lines.push("showpage".into());
    lines.push("%%EOF".into());
    Ok(format!("{}\n", lines.join("\n")).into_bytes())
}

fn write_dxf(svg: &str) -> Result<Vec<u8>> {
    let (_, height) = dimensions(svg);
    let mut lines: Vec<String> = [
        "0",
        "SECTION",
        "2",
        "HEADER",
        "9",
        "$INSUNITS",
        "70",
        "4",
        "0",
        "ENDSEC",
        "0",
        "SECTION",
        "2",
        "ENTITIES",
    ]
    .iter()
    .map(|line| line.to_string())
    .collect();
    let write_polyline = |lines: &mut Vec<String>, points: &[[f64; 2]]| {
        if points.len() < 2 {
            return;
        }
        lines.push("0".into());
        lines.push("LWPOLYLINE".into());
        lines.push("8".into());
        lines.push("0".into());
        lines.push("90".into());
        lines.push(points.len().to_string());
        lines.push("70".into());
        lines.push("0".into());
        for [x, y] in points {
            lines.push("10".into());
            lines.push(format_number(*x));
            lines.push("20".into());
            lines.push(format_number(height - y));
        }
    };
    let visible = strip_hidden_paths(svg);
    for path in collect_paths(&visible) {
        let mut points: Vec<[f64; 2]> = Vec::new();
        let mut current = [0.0, 0.0];
        let mut start = [0.0, 0.0];
        for segment in parse_path(&path.d)? {
            match segment {
                Segment::Move { x, y } => {
                    write_polyline(&mut lines, &points);
                    points.clear();
                    current = [x, y];
                    start = current;
                    points.push(current);
                }
                Segment::Line { x, y } => {
                    current = [x, y];
                    points.push(current);
                }
                Segment::Cubic {
                    x1,
                    y1,
                    x2,
                    y2,
                    x,
                    y,
                } => {
                    let origin = current;
                    for step in 1..=12 {
                        let t = step as f64 / 12.0;
                        let u = 1.0 - t;
                        points.push([
                            u * u * u * origin[0]
                                + 3.0 * u * u * t * x1
                                + 3.0 * u * t * t * x2
                                + t * t * t * x,
                            u * u * u * origin[1]
                                + 3.0 * u * u * t * y1
                                + 3.0 * u * t * t * y2
                                + t * t * t * y,
                        ]);
                    }
                    current = [x, y];
                }
                Segment::Close => {
                    points.push(start);
                    write_polyline(&mut lines, &points);
                    points.clear();
                    current = start;
                }
            }
        }
        write_polyline(&mut lines, &points);
    }
    lines.push("0".into());
    lines.push("ENDSEC".into());
    lines.push("0".into());
    lines.push("EOF".into());
    Ok(format!("{}\n", lines.join("\n")).into_bytes())
}

/// A single linear or radial gradient fill recovered from a traced SVG, expressed as CSS.
#[derive(Debug, Clone, PartialEq)]
pub struct SimpleGradient {
    /// The `background-image` value (`linear-gradient(...)` or `radial-gradient(...)`).
    pub css: String,
    pub width: f64,
    pub height: f64,
}

fn tag_attr(tag: &str, name: &str) -> Option<String> {
    let needle = format!(" {name}=\"");
    let start = tag.find(&needle)? + needle.len();
    let end = tag[start..].find('"')? + start;
    Some(tag[start..end].to_string())
}

fn tag_num(tag: &str, name: &str, default: f64) -> f64 {
    tag_attr(tag, name)
        .and_then(|v| v.trim_end_matches('%').parse::<f64>().ok())
        .unwrap_or(default)
}

/// Returns the CSS equivalent when the SVG is exactly one linear or radial gradient
/// painted over the canvas (no traced paths, masks, images, or mesh bands).
pub fn simple_gradient(svg: &str) -> Option<SimpleGradient> {
    if svg.contains("<path") || svg.contains("<mask") || svg.contains("<image") {
        return None;
    }
    let linear = svg.matches("<linearGradient").count();
    let radial = svg.matches("<radialGradient").count();
    if linear + radial != 1 {
        return None;
    }
    let (width, height) = dimensions(svg);
    if width <= 0.0 || height <= 0.0 {
        return None;
    }
    let (open, tag_name) = if linear == 1 {
        (svg.find("<linearGradient")?, "linearGradient")
    } else {
        (svg.find("<radialGradient")?, "radialGradient")
    };
    let open_end = svg[open..].find('>')? + open;
    let open_tag = &svg[open..=open_end];
    let close = svg[open_end..].find(&format!("</{tag_name}>"))? + open_end;
    let body = &svg[open_end + 1..close];

    let mut stops: Vec<(f64, String)> = Vec::new();
    for part in body.split("<stop").skip(1) {
        let tag = format!(" {}", part.split('>').next().unwrap_or("").trim_start());
        let offset = tag_num(&tag, "offset", 0.0);
        let offset = if tag_attr(&tag, "offset").is_some_and(|v| v.ends_with('%')) {
            offset / 100.0
        } else {
            offset
        };
        let color = tag_attr(&tag, "stop-color")?;
        let opacity = tag_num(&tag, "stop-opacity", 1.0).clamp(0.0, 1.0);
        let value = if opacity < 0.999 && color.starts_with('#') && color.len() == 7 {
            let channel = |i: usize| u8::from_str_radix(&color[i..i + 2], 16).unwrap_or(0);
            format!(
                "rgba({}, {}, {}, {})",
                channel(1),
                channel(3),
                channel(5),
                format_number(opacity)
            )
        } else {
            color
        };
        stops.push((offset.clamp(0.0, 1.0), value));
    }
    if stops.len() < 2 {
        return None;
    }

    let css = if tag_name == "linearGradient" {
        let x1 = tag_num(open_tag, "x1", 0.0);
        let y1 = tag_num(open_tag, "y1", 0.0);
        let x2 = tag_num(open_tag, "x2", width);
        let y2 = tag_num(open_tag, "y2", 0.0);
        let (dx, dy) = (x2 - x1, y2 - y1);
        let len = (dx * dx + dy * dy).sqrt();
        if len < f64::EPSILON {
            return None;
        }
        let (ux, uy) = (dx / len, dy / len);
        // CSS gradient line spans the box projected on the direction, centered on the box.
        let css_len = (width * ux).abs() + (height * uy).abs();
        let start_x = width / 2.0 - ux * css_len / 2.0;
        let start_y = height / 2.0 - uy * css_len / 2.0;
        let proj = (x1 - start_x) * ux + (y1 - start_y) * uy;
        let mut angle = dx.atan2(-dy).to_degrees();
        if angle < 0.0 {
            angle += 360.0;
        }
        let list = stops
            .iter()
            .map(|(t, color)| {
                let pos = (proj + t * len) / css_len * 100.0;
                format!("{color} {}%", format_number((pos * 100.0).round() / 100.0))
            })
            .collect::<Vec<_>>()
            .join(", ");
        format!("linear-gradient({}deg, {list})", format_number(angle))
    } else {
        let cx = tag_num(open_tag, "cx", width / 2.0);
        let cy = tag_num(open_tag, "cy", height / 2.0);
        let r = tag_num(open_tag, "r", width.max(height) / 2.0);
        if r <= 0.0 {
            return None;
        }
        let list = stops
            .iter()
            .map(|(t, color)| format!("{color} {}%", format_number((t * 10000.0).round() / 100.0)))
            .collect::<Vec<_>>()
            .join(", ");
        format!(
            "radial-gradient(circle {}px at {}px {}px, {list})",
            format_number(r),
            format_number(cx),
            format_number(cy)
        )
    };
    Some(SimpleGradient { css, width, height })
}

fn gradient_css_text(g: &SimpleGradient) -> String {
    format!(
        ".gradient {{\n  width: {}px;\n  height: {}px;\n  background-image: {};\n}}\n",
        format_number(g.width),
        format_number(g.height),
        g.css
    )
}

fn gradient_html_text(g: &SimpleGradient) -> String {
    format!(
        "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>img2svg gradient</title>\n<style>\nbody {{ margin: 0; min-height: 100vh; display: grid; place-items: center; background: #0f172a; }}\n{}</style>\n</head>\n<body>\n<div class=\"gradient\"></div>\n</body>\n</html>\n",
        gradient_css_text(g)
    )
}

fn require_gradient(svg: &str, label: &str) -> Result<SimpleGradient> {
    simple_gradient(svg).ok_or_else(|| {
        Error::UnsupportedFormat(format!(
            "{label} export needs a single linear or radial gradient"
        ))
    })
}

/// Encode a traced SVG in the requested format.
/// `scale` only affects raster formats.
pub fn export(svg: &str, format: ExportFormat, scale: u32) -> Result<Vec<u8>> {
    match format {
        ExportFormat::Css => Ok(gradient_css_text(&require_gradient(svg, "CSS")?).into_bytes()),
        ExportFormat::Html => Ok(gradient_html_text(&require_gradient(svg, "HTML")?).into_bytes()),
        ExportFormat::Svg => Ok(svg.as_bytes().to_vec()),
        ExportFormat::Svgz => write_svgz(svg),
        ExportFormat::Zip => write_zip(svg),
        ExportFormat::Pdf => write_pdf(svg),
        ExportFormat::Eps => write_eps(svg),
        ExportFormat::Dxf => write_dxf(svg),
        ExportFormat::Png
        | ExportFormat::Jpg
        | ExportFormat::Webp
        | ExportFormat::Tiff
        | ExportFormat::Avif => raster::encode(svg, format, scale.max(1)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10" viewBox="0 0 20 10"><path d="M2 2 L18 2 L18 8 Z" fill="#ff0000"/></svg>"##;

    #[test]
    fn every_format_exports_and_names_itself() {
        let formats = [
            ExportFormat::Svg,
            ExportFormat::Svgz,
            ExportFormat::Zip,
            ExportFormat::Pdf,
            ExportFormat::Eps,
            ExportFormat::Dxf,
            ExportFormat::Png,
            ExportFormat::Jpg,
            ExportFormat::Webp,
            ExportFormat::Tiff,
            ExportFormat::Avif,
        ];
        for format in formats {
            let bytes = export(SVG, format, 1).unwrap();
            assert!(!bytes.is_empty(), "{format:?} exported nothing");
            assert!(!format.extension().is_empty());
            assert!(format.mime().contains('/'));
        }
    }

    #[test]
    fn css_and_html_export_only_single_gradients() {
        let linear = r##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="100" viewBox="0 0 200 100"><defs><linearGradient id="gradient" gradientUnits="userSpaceOnUse" x1="0" y1="50" x2="200" y2="50"><stop offset="0" stop-color="#ff0000"/><stop offset="1" stop-color="#0000ff"/></linearGradient></defs><rect width="200" height="100" fill="url(#gradient)"/></svg>"##;
        let g = simple_gradient(linear).expect("simple linear gradient");
        assert_eq!(g.css, "linear-gradient(90deg, #ff0000 0%, #0000ff 100%)");
        let css = String::from_utf8(export(linear, ExportFormat::Css, 1).unwrap()).unwrap();
        assert!(
            css.contains("width: 200px;")
                && css.contains("background-image: linear-gradient(90deg")
        );
        let html = String::from_utf8(export(linear, ExportFormat::Html, 1).unwrap()).unwrap();
        assert!(html.starts_with("<!DOCTYPE html>") && html.contains("class=\"gradient\""));

        let radial = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100" viewBox="0 0 100 100"><defs><radialGradient id="gradient" gradientUnits="userSpaceOnUse" cx="50" cy="50" r="40"><stop offset="0" stop-color="#ffffff"/><stop offset="1" stop-color="#000000" stop-opacity="0.5"/></radialGradient></defs><rect width="100" height="100" fill="url(#gradient)"/></svg>"##;
        let r = simple_gradient(radial).expect("simple radial gradient");
        assert!(r
            .css
            .starts_with("radial-gradient(circle 40px at 50px 50px,"));
        assert!(r.css.contains("rgba(0, 0, 0, 0.5) 100%"));

        // Counter-cases: traced paths and mesh bands are not simple gradients.
        assert!(simple_gradient(SVG).is_none());
        assert!(export(SVG, ExportFormat::Css, 1).is_err());
        let mesh = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"10\" height=\"10\"><defs><linearGradient id=\"row-0\"><stop offset=\"0\" stop-color=\"#000000\"/><stop offset=\"1\" stop-color=\"#ffffff\"/></linearGradient><linearGradient id=\"row-1\"><stop offset=\"0\" stop-color=\"#000000\"/><stop offset=\"1\" stop-color=\"#ffffff\"/></linearGradient><mask id=\"mask-1\"></mask></defs></svg>";
        assert!(simple_gradient(mesh).is_none());
    }

    #[test]
    fn parses_back_every_single_file_extension() {
        for format in [
            ExportFormat::Svg,
            ExportFormat::Svgz,
            ExportFormat::Pdf,
            ExportFormat::Eps,
            ExportFormat::Dxf,
            ExportFormat::Png,
            ExportFormat::Jpg,
            ExportFormat::Webp,
            ExportFormat::Tiff,
            ExportFormat::Avif,
        ] {
            assert_eq!(ExportFormat::parse(format.extension()).unwrap(), format);
        }
    }

    #[test]
    fn parses_formats_with_or_without_dot() {
        assert_eq!(ExportFormat::parse(".SVGZ").unwrap(), ExportFormat::Svgz);
        assert_eq!(ExportFormat::parse("jpeg").unwrap(), ExportFormat::Jpg);
        assert!(ExportFormat::parse("bmp").is_err());
    }

    #[test]
    fn pdf_has_a_valid_skeleton() {
        let pdf = write_pdf(SVG).unwrap();
        let text = String::from_utf8(pdf).unwrap();
        assert!(text.starts_with("%PDF-1.4"));
        assert!(text.contains("/MediaBox [0 0 20 10]"));
        assert!(text.trim_end().ends_with("%%EOF"));
        assert!(text.contains("startxref"));
    }

    #[test]
    fn exports_curved_paths_to_pdf_eps_and_dxf() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10" viewBox="0 0 20 10"><path d="M2 2 C 6 2 10 8 18 8 Z" fill="#ff0000"/></svg>"##;
        for format in [ExportFormat::Pdf, ExportFormat::Eps, ExportFormat::Dxf] {
            assert!(!export(svg, format, 1).unwrap().is_empty());
        }
    }

    #[test]
    fn eps_uses_the_svg_height_for_flipping() {
        let eps = String::from_utf8(write_eps(SVG).unwrap()).unwrap();
        assert!(eps.contains("%%BoundingBox: 0 0 20 10"));
        assert!(eps.contains("1 0 0 setrgbcolor"));
        assert!(eps.contains("2 8 moveto"));
    }

    #[test]
    fn dxf_contains_a_polyline() {
        let dxf = String::from_utf8(write_dxf(SVG).unwrap()).unwrap();
        assert!(dxf.contains("LWPOLYLINE"));
        assert!(dxf.contains("$INSUNITS"));
        assert!(dxf.ends_with("EOF\n"));
    }

    #[test]
    fn svgz_is_gzip() {
        let bytes = export(SVG, ExportFormat::Svgz, 1).unwrap();
        assert_eq!(&bytes[..2], &[0x1f, 0x8b]);
    }

    #[test]
    fn decode_svg_and_svgz_round_trip() {
        let plain = decode_svg_or_svgz(SVG.as_bytes()).unwrap();
        assert_eq!(plain, SVG);

        let svgz = export(SVG, ExportFormat::Svgz, 1).unwrap();
        let decoded = decode_svg_or_svgz(&svgz).unwrap();
        assert_eq!(decoded, SVG);

        assert!(decode_svg_or_svgz(b"not an svg").is_err());
        assert!(decode_svg_or_svgz(b"").is_err());
    }

    #[test]
    fn zip_contains_both_svg_files() {
        let bytes = export(SVG, ExportFormat::Zip, 1).unwrap();
        let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        assert_eq!(archive.len(), 2);
        assert!(archive.by_name("output.svg").is_ok());
        assert!(archive.by_name("preview.svg").is_ok());
    }

    #[test]
    fn raster_exports_have_the_expected_magic() {
        let png = export(SVG, ExportFormat::Png, 1).unwrap();
        assert_eq!(&png[..4], b"\x89PNG");
        let jpg = export(SVG, ExportFormat::Jpg, 1).unwrap();
        assert_eq!(&jpg[..2], &[0xff, 0xd8]);
        let webp = export(SVG, ExportFormat::Webp, 1).unwrap();
        assert_eq!(&webp[..4], b"RIFF");
        let tiff = export(SVG, ExportFormat::Tiff, 1).unwrap();
        assert_eq!(&tiff[..4], b"II*\0");
    }

    #[test]
    fn minify_svg_strips_metadata_and_inter_tag_whitespace() {
        let raw = r##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10" data-resolution="900" data-palette="3" data-layers="10,20,30">
  <path d="M0 0 L10 10 Z" fill="#ff0000"/>
</svg>"##;
        let minified = minify_svg(raw);
        assert!(!minified.contains("data-resolution="));
        assert!(!minified.contains("data-palette="));
        assert!(!minified.contains("data-layers="));
        assert!(!minified.contains('\n'));
        assert!(minified.contains(r##"fill="#ff0000"/>"##));
    }

    #[test]
    fn vector_exports_omit_hidden_layers() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10" viewBox="0 0 20 10">
<path d="M2 2 L10 2 L10 8 Z" fill="#ff0000"/>
<path d="M12 2 L18 2 L18 8 Z" fill="#00ff00" display="none"/>
</svg>"##;
        let pdf = String::from_utf8(write_pdf(svg).unwrap()).unwrap();
        assert!(pdf.contains("1 0 0 rg"));
        assert!(!pdf.contains("0 1 0 rg"));
        let eps = String::from_utf8(write_eps(svg).unwrap()).unwrap();
        assert!(eps.contains("1 0 0 setrgbcolor"));
        assert!(!eps.contains("0 1 0 setrgbcolor"));
    }

    #[test]
    fn strip_data_attributes_handles_malformed_quotes() {
        assert_eq!(
            strip_data_attributes(r#"<svg data-x="a" data-y='b'/>"#),
            r#"<svg/>"#
        );
        assert_eq!(
            strip_data_attributes(r#"<svg data-x="a/>"#),
            r#"<svg data-x="a/>"#
        );
        assert_eq!(strip_data_attributes(r#"<svg data-x/>"#), r#"<svgdata-x/>"#);
        assert_eq!(
            strip_data_attributes(r#"<svg data-x=5/>"#),
            r#"<svgdata-x=5/>"#
        );
    }

    #[test]
    fn minify_svg_handles_unclosed_tags_and_trailing_text() {
        assert_eq!(minify_svg("<svg width=\"1\""), "<svg width=\"1\"");
        assert_eq!(minify_svg("<svg>  text  </svg>"), "<svg>text</svg>");
    }

    #[test]
    fn simple_gradient_rejects_degenerate_gradients() {
        let zero_len = r##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><defs><linearGradient id="g" x1="5" y1="5" x2="5" y2="5"><stop offset="0" stop-color="#000000"/><stop offset="1" stop-color="#ffffff"/></linearGradient></defs></svg>"##;
        assert!(simple_gradient(zero_len).is_none());
        let one_stop = r##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><defs><linearGradient id="g"><stop offset="0" stop-color="#000000"/></linearGradient></defs></svg>"##;
        assert!(simple_gradient(one_stop).is_none());
        let zero_r = r##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><defs><radialGradient id="g" r="0"><stop offset="0" stop-color="#000000"/><stop offset="1" stop-color="#ffffff"/></radialGradient></defs></svg>"##;
        assert!(simple_gradient(zero_r).is_none());
        let no_dims = r##"<svg xmlns="http://www.w3.org/2000/svg"><defs><linearGradient id="g"><stop offset="0" stop-color="#000000"/><stop offset="1" stop-color="#ffffff"/></linearGradient></defs></svg>"##;
        assert!(simple_gradient(no_dims).is_some());
        let percent = r##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><defs><linearGradient id="g" x1="0%" y1="0" x2="100%" y2="0"><stop offset="50%" stop-color="#000000"/><stop offset="100%" stop-color="#ffffff"/></linearGradient></defs></svg>"##;
        assert!(simple_gradient(percent).is_some());
    }

    #[test]
    fn tag_helpers_read_and_default() {
        assert_eq!(tag_attr(r#"<g x="1"/>"#, "x").as_deref(), Some("1"));
        assert_eq!(tag_attr(r#"<g/>"#, "x"), None);
        assert_eq!(tag_num(r#"<g x="2.5"/>"#, "x", 9.0), 2.5);
        assert_eq!(tag_num(r#"<g x="50%"/>"#, "x", 9.0), 50.0);
        assert_eq!(tag_num(r#"<g/>"#, "x", 9.0), 9.0);
    }

    #[test]
    fn dxf_skips_single_point_polylines() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10" viewBox="0 0 20 10"><path d="M5 5" fill="#ff0000"/></svg>"##;
        let dxf = String::from_utf8(write_dxf(svg).unwrap()).unwrap();
        assert!(!dxf.contains("LWPOLYLINE"));
    }
}
