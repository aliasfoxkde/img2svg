use crate::error::{Error, Result};
use crate::raster;
use crate::svg::{collect_paths, dimensions, format_number, parse_path, Segment};
use flate2::write::GzEncoder;
use flate2::Compression;
use std::io::Write;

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

/// Encode a traced SVG in the requested format.
/// `scale` only affects raster formats.
pub fn export(svg: &str, format: ExportFormat, scale: u32) -> Result<Vec<u8>> {
    match format {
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
}
