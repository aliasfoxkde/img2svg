use crate::error::{Error, Result};

/// Absolute path segments used by every vector exporter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Segment {
    Move {
        x: f64,
        y: f64,
    },
    Line {
        x: f64,
        y: f64,
    },
    Cubic {
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        x: f64,
        y: f64,
    },
    Close,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Token {
    Command(char),
    Number(f64),
}

/// Convert an SVG endpoint-parameterized elliptical arc to cubic segments.
/// Each segment spans at most 90 degrees, keeping the standard cubic arc
/// approximation's radial error bounded and predictable.
#[allow(clippy::too_many_arguments)]
fn arc_to_cubics(
    x1: f64,
    y1: f64,
    rx: f64,
    ry: f64,
    rotation: f64,
    large_arc: bool,
    sweep: bool,
    x2: f64,
    y2: f64,
) -> Vec<Segment> {
    let (rx, ry) = (rx.abs(), ry.abs());
    if (x1 - x2).abs() < 1e-12 && (y1 - y2).abs() < 1e-12 {
        return Vec::new();
    }
    if rx < 1e-12 || ry < 1e-12 {
        return vec![Segment::Line { x: x2, y: y2 }];
    }
    let phi = rotation.to_radians().rem_euclid(std::f64::consts::TAU);
    let (sin_phi, cos_phi) = phi.sin_cos();
    let dx = (x1 - x2) * 0.5;
    let dy = (y1 - y2) * 0.5;
    let xp = cos_phi * dx + sin_phi * dy;
    let yp = -sin_phi * dx + cos_phi * dy;
    let scale = (xp * xp / (rx * rx) + yp * yp / (ry * ry)).sqrt();
    let (rx, ry) = if scale > 1.0 {
        (rx * scale, ry * scale)
    } else {
        (rx, ry)
    };
    let numerator = (rx * rx * ry * ry - rx * rx * yp * yp - ry * ry * xp * xp).max(0.0);
    let denominator = rx * rx * yp * yp + ry * ry * xp * xp;
    let sign = if large_arc == sweep { -1.0 } else { 1.0 };
    let factor = if denominator <= 1e-24 {
        0.0
    } else {
        sign * (numerator / denominator).sqrt()
    };
    let cxp = factor * rx * yp / ry;
    let cyp = factor * -ry * xp / rx;
    let cx = cos_phi * cxp - sin_phi * cyp + (x1 + x2) * 0.5;
    let cy = sin_phi * cxp + cos_phi * cyp + (y1 + y2) * 0.5;
    let angle = |ux: f64, uy: f64, vx: f64, vy: f64| (ux * vy - uy * vx).atan2(ux * vx + uy * vy);
    let ux = (xp - cxp) / rx;
    let uy = (yp - cyp) / ry;
    let vx = (-xp - cxp) / rx;
    let vy = (-yp - cyp) / ry;
    let theta = angle(1.0, 0.0, ux, uy);
    let mut delta = angle(ux, uy, vx, vy);
    if !sweep && delta > 0.0 {
        delta -= std::f64::consts::TAU;
    }
    if sweep && delta < 0.0 {
        delta += std::f64::consts::TAU;
    }
    let count = (delta.abs() / std::f64::consts::FRAC_PI_2).ceil().max(1.0) as usize;
    let step = delta / count as f64;
    let point = |t: f64| {
        let (s, c) = t.sin_cos();
        (
            cx + rx * c * cos_phi - ry * s * sin_phi,
            cy + rx * c * sin_phi + ry * s * cos_phi,
        )
    };
    let deriv = |t: f64| {
        let (s, c) = t.sin_cos();
        (
            -rx * s * cos_phi - ry * c * sin_phi,
            -rx * s * sin_phi + ry * c * cos_phi,
        )
    };
    let mut result = Vec::with_capacity(count);
    for i in 0..count {
        let a = theta + step * i as f64;
        let b = a + step;
        let alpha = 4.0 / 3.0 * (step * 0.25).tan();
        let (p1x, p1y) = point(a);
        let (p2x, p2y) = point(b);
        let (d1x, d1y) = deriv(a);
        let (d2x, d2y) = deriv(b);
        let (c1x, c1y) = (p1x + alpha * d1x, p1y + alpha * d1y);
        let (c2x, c2y) = (p2x - alpha * d2x, p2y - alpha * d2y);
        let (ex, ey) = if i + 1 == count { (x2, y2) } else { (p2x, p2y) };
        result.push(Segment::Cubic {
            x1: c1x,
            y1: c1y,
            x2: c2x,
            y2: c2y,
            x: ex,
            y: ey,
        });
    }
    result
}

fn tokenize(data: &str) -> Vec<Token> {
    let bytes = data.as_bytes();
    let mut tokens = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        let byte = bytes[index];
        let ch = byte as char;
        if ch.is_ascii_alphabetic() {
            tokens.push(Token::Command(ch));
            index += 1;
        } else if ch.is_ascii_whitespace() || ch == ',' {
            index += 1;
        } else {
            let start = index;
            if byte == b'+' || byte == b'-' {
                index += 1;
            }
            let mut digits = 0;
            let mut dot = false;
            while index < bytes.len() {
                let next = bytes[index];
                if next.is_ascii_digit() {
                    digits += 1;
                    index += 1;
                } else if next == b'.' && !dot {
                    dot = true;
                    index += 1;
                } else {
                    break;
                }
            }
            if index < bytes.len() && (bytes[index] == b'e' || bytes[index] == b'E') {
                let exponent = index;
                index += 1;
                if index < bytes.len() && (bytes[index] == b'+' || bytes[index] == b'-') {
                    index += 1;
                }
                if index < bytes.len() && bytes[index].is_ascii_digit() {
                    while index < bytes.len() && bytes[index].is_ascii_digit() {
                        index += 1;
                    }
                } else {
                    index = exponent;
                }
            }
            if digits == 0 {
                index = start + 1;
                continue;
            }
            if let Ok(value) = data[start..index].parse::<f64>() {
                tokens.push(Token::Number(value));
            }
        }
    }
    tokens
}

/// Parse SVG path data into absolute move/line/cubic/close segments.
pub fn parse_path(data: &str) -> Result<Vec<Segment>> {
    let tokens = tokenize(data);
    let mut segments = Vec::new();
    let mut index = 0usize;
    let mut command = '\0';
    let (mut x, mut y) = (0.0f64, 0.0f64);
    let (mut start_x, mut start_y) = (0.0f64, 0.0f64);
    let mut previous = '\0';
    let (mut control_x, mut control_y) = (0.0f64, 0.0f64);

    let number = |tokens: &[Token], index: usize| -> Option<f64> {
        match tokens.get(index) {
            Some(Token::Number(value)) if value.is_finite() => Some(*value),
            _ => None,
        }
    };

    while index < tokens.len() {
        if let Some(Token::Command(next)) = tokens.get(index) {
            command = *next;
            index += 1;
        }
        if command == '\0' {
            return Err(Error::Path("missing command".into()));
        }
        let upper = command.to_ascii_uppercase();
        let relative = command != upper;
        if upper == 'Z' {
            segments.push(Segment::Close);
            x = start_x;
            y = start_y;
            previous = upper;
            command = '\0';
            continue;
        }
        let count = match upper {
            'M' | 'L' | 'T' => 2,
            'H' | 'V' => 1,
            'C' => 6,
            'S' | 'Q' => 4,
            'A' => 7,
            _ => return Err(Error::Path(format!("unsupported command {command}"))),
        };
        if index + count > tokens.len() {
            return Err(Error::Path("truncated command".into()));
        }
        let mut values = [0.0f64; 7];
        for slot in values.iter_mut().take(count) {
            *slot = number(&tokens, index).ok_or_else(|| Error::Path("invalid number".into()))?;
            index += 1;
        }
        let point = |px: f64, py: f64| {
            if relative {
                (x + px, y + py)
            } else {
                (px, py)
            }
        };
        match upper {
            'M' | 'L' | 'T' => {
                let (nx, ny) = point(values[0], values[1]);
                if upper == 'T' {
                    let (qx, qy) = if previous == 'Q' || previous == 'T' {
                        (2.0 * x - control_x, 2.0 * y - control_y)
                    } else {
                        (x, y)
                    };
                    segments.push(Segment::Cubic {
                        x1: x + (qx - x) * 2.0 / 3.0,
                        y1: y + (qy - y) * 2.0 / 3.0,
                        x2: nx + (qx - nx) * 2.0 / 3.0,
                        y2: ny + (qy - ny) * 2.0 / 3.0,
                        x: nx,
                        y: ny,
                    });
                    control_x = qx;
                    control_y = qy;
                } else if upper == 'M' {
                    segments.push(Segment::Move { x: nx, y: ny });
                    start_x = nx;
                    start_y = ny;
                } else {
                    segments.push(Segment::Line { x: nx, y: ny });
                }
                x = nx;
                y = ny;
                if upper != 'T' {
                    control_x = x;
                    control_y = y;
                }
                previous = upper;
                if upper == 'M' {
                    command = if relative { 'l' } else { 'L' };
                }
            }
            'H' | 'V' => {
                if upper == 'H' {
                    x = if relative { x + values[0] } else { values[0] };
                } else {
                    y = if relative { y + values[0] } else { values[0] };
                }
                segments.push(Segment::Line { x, y });
                control_x = x;
                control_y = y;
                previous = upper;
            }
            'C' | 'S' => {
                let (x1, y1, x2, y2, nx, ny);
                if upper == 'C' {
                    let (mut ax, mut ay, mut bx, mut by, mut cx, mut cy) = (
                        values[0], values[1], values[2], values[3], values[4], values[5],
                    );
                    if relative {
                        ax += x;
                        ay += y;
                        bx += x;
                        by += y;
                        cx += x;
                        cy += y;
                    }
                    (x1, y1, x2, y2, nx, ny) = (ax, ay, bx, by, cx, cy);
                } else {
                    let (mut bx, mut by, mut cx, mut cy) =
                        (values[0], values[1], values[2], values[3]);
                    if relative {
                        bx += x;
                        by += y;
                        cx += x;
                        cy += y;
                    }
                    (x2, y2, nx, ny) = (bx, by, cx, cy);
                    (x1, y1) = if previous == 'C' || previous == 'S' {
                        (2.0 * x - control_x, 2.0 * y - control_y)
                    } else {
                        (x, y)
                    };
                }
                segments.push(Segment::Cubic {
                    x1,
                    y1,
                    x2,
                    y2,
                    x: nx,
                    y: ny,
                });
                x = nx;
                y = ny;
                control_x = x2;
                control_y = y2;
                previous = upper;
            }
            'Q' => {
                let (mut qx, mut qy, mut nx, mut ny) = (values[0], values[1], values[2], values[3]);
                if relative {
                    qx += x;
                    qy += y;
                    nx += x;
                    ny += y;
                }
                segments.push(Segment::Cubic {
                    x1: x + (qx - x) * 2.0 / 3.0,
                    y1: y + (qy - y) * 2.0 / 3.0,
                    x2: nx + (qx - nx) * 2.0 / 3.0,
                    y2: ny + (qy - ny) * 2.0 / 3.0,
                    x: nx,
                    y: ny,
                });
                x = nx;
                y = ny;
                control_x = qx;
                control_y = qy;
                previous = upper;
            }
            'A' => {
                if !matches!(values[3], 0.0 | 1.0) || !matches!(values[4], 0.0 | 1.0) {
                    return Err(Error::Path("arc flags must be 0 or 1".into()));
                }
                let (nx, ny) = point(values[5], values[6]);
                segments.extend(arc_to_cubics(
                    x,
                    y,
                    values[0],
                    values[1],
                    values[2],
                    values[3] != 0.0,
                    values[4] != 0.0,
                    nx,
                    ny,
                ));
                x = nx;
                y = ny;
                control_x = x;
                control_y = y;
                previous = upper;
            }
            _ => unreachable!(),
        }
    }
    Ok(segments)
}

/// Append a formatted SVG coordinate with up to 3 decimal places directly into `out`,
/// avoiding per-coordinate heap allocations in hot path-encoding loops.
pub fn write_number(out: &mut String, value: f64) {
    use std::fmt::Write;
    let value = if value.abs() < 0.0005 { 0.0 } else { value };
    let start = out.len();
    let _ = write!(out, "{value:.3}");
    while out.len() > start && out.ends_with('0') {
        out.pop();
    }
    if out.len() > start && out.ends_with('.') {
        out.pop();
    }
    if &out[start..] == "-0" {
        out.truncate(start);
        out.push('0');
    }
}

pub fn format_number(value: f64) -> String {
    let mut text = String::with_capacity(12);
    write_number(&mut text, value);
    text
}

/// Re-emit path data as absolute segments shifted by `(dx, dy)`.
pub fn offset_path_data(data: &str, dx: f64, dy: f64) -> Result<String> {
    let mut out = String::new();
    for segment in parse_path(data)? {
        match segment {
            Segment::Move { x, y } => {
                out.push_str(&format!(
                    "M{} {}",
                    format_number(x + dx),
                    format_number(y + dy)
                ));
            }
            Segment::Line { x, y } => {
                out.push_str(&format!(
                    "L{} {}",
                    format_number(x + dx),
                    format_number(y + dy)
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
                out.push_str(&format!(
                    "C{} {} {} {} {} {}",
                    format_number(x1 + dx),
                    format_number(y1 + dy),
                    format_number(x2 + dx),
                    format_number(y2 + dy),
                    format_number(x + dx),
                    format_number(y + dy)
                ));
            }
            Segment::Close => out.push('Z'),
        }
    }
    Ok(out)
}

/// Parse the affine transform declared on the first group of an SVG fragment.
/// Potrace emits `translate(0,height) scale(0.1,-0.1)`; exports parse raw path
/// data, so the transform has to be baked into the coordinates.
pub fn group_transform(svg: &str) -> Option<[f64; 6]> {
    let index = svg.find("transform=\"")?;
    let start = index + "transform=\"".len();
    let end = start + svg[start..].find('"')?;
    let mut matrix = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
    for part in svg[start..end].split(')') {
        let part = part.trim();
        if let Some(values) = part.strip_prefix("translate(") {
            let mut numbers = values.split([',', ' ']).filter(|value| !value.is_empty());
            let tx = numbers
                .next()
                .and_then(|value| value.parse::<f64>().ok())
                .unwrap_or(0.0);
            let ty = numbers
                .next()
                .and_then(|value| value.parse::<f64>().ok())
                .unwrap_or(0.0);
            matrix = multiply_transform(matrix, [1.0, 0.0, 0.0, 1.0, tx, ty]);
        } else if let Some(values) = part.strip_prefix("scale(") {
            let mut numbers = values.split([',', ' ']).filter(|value| !value.is_empty());
            let sx = numbers
                .next()
                .and_then(|value| value.parse::<f64>().ok())
                .unwrap_or(1.0);
            let sy = numbers
                .next()
                .and_then(|value| value.parse::<f64>().ok())
                .unwrap_or(1.0);
            matrix = multiply_transform(matrix, [sx, 0.0, 0.0, sy, 0.0, 0.0]);
        }
    }
    Some(matrix)
}

fn multiply_transform(m: [f64; 6], n: [f64; 6]) -> [f64; 6] {
    [
        m[0] * n[0] + m[2] * n[1],
        m[1] * n[0] + m[3] * n[1],
        m[0] * n[2] + m[2] * n[3],
        m[1] * n[2] + m[3] * n[3],
        m[0] * n[4] + m[2] * n[5] + m[4],
        m[1] * n[4] + m[3] * n[5] + m[5],
    ]
}

/// Apply an affine matrix `[a, b, c, d, e, f]` to path data and re-emit it as
/// absolute move/line/cubic/close segments.
pub fn transform_path_data(data: &str, matrix: [f64; 6]) -> Result<String> {
    let [a, b, c, d, e, f] = matrix;
    let point = |x: f64, y: f64| (a * x + c * y + e, b * x + d * y + f);
    let mut out = String::new();
    for segment in parse_path(data)? {
        match segment {
            Segment::Move { x, y } => {
                let (x, y) = point(x, y);
                out.push_str(&format!("M{} {}", format_number(x), format_number(y)));
            }
            Segment::Line { x, y } => {
                let (x, y) = point(x, y);
                out.push_str(&format!("L{} {}", format_number(x), format_number(y)));
            }
            Segment::Cubic {
                x1,
                y1,
                x2,
                y2,
                x,
                y,
            } => {
                let (x1, y1) = point(x1, y1);
                let (x2, y2) = point(x2, y2);
                let (x, y) = point(x, y);
                out.push_str(&format!(
                    "C{} {} {} {} {} {}",
                    format_number(x1),
                    format_number(y1),
                    format_number(x2),
                    format_number(y2),
                    format_number(x),
                    format_number(y)
                ));
            }
            Segment::Close => out.push('Z'),
        }
    }
    Ok(out)
}

/// Drop subpaths whose area is below `min_area` square pixels and round
/// coordinates: `precision` 0 keeps the default output, 1 rounds to a tenth
/// of a pixel, 2 to whole pixels.
pub fn clean_paths(svg: &str, min_area: f64, precision: u8) -> String {
    if min_area <= 0.0 && precision == 0 && !svg.contains("d=\"\"") {
        return svg.to_string();
    }
    let mut out = String::with_capacity(svg.len());
    let mut rest = svg;
    while let Some(start) = rest.find("<path") {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let end = rest
            .find("/>")
            .map(|at| at + 2)
            .or_else(|| rest.find('>').map(|at| at + 1))
            .unwrap_or(rest.len());
        let tag = &rest[..end];
        let attrs = attributes(tag);
        let stroke_only = attrs
            .iter()
            .find(|(key, _)| *key == "fill")
            .is_some_and(|(_, value)| value.trim().eq_ignore_ascii_case("none"));
        let data = attrs
            .iter()
            .find(|(key, _)| *key == "d")
            .map(|(_, value)| value.to_string());
        match data.map(|data| parse_path(&data)) {
            Some(Ok(segments)) => {
                let area_limit = if stroke_only { 0.0 } else { min_area };
                let kept = keep_large_subpaths(&segments, area_limit);
                if !kept.is_empty() {
                    let text = emit_segments(&kept, precision);
                    out.push_str(&replace_attribute(tag, "d", &text));
                }
            }
            _ => out.push_str(tag),
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

fn keep_large_subpaths(segments: &[Segment], min_area: f64) -> Vec<Segment> {
    let mut kept = Vec::with_capacity(segments.len());
    let mut points: Vec<(f64, f64)> = Vec::new();
    let mut start = (0.0, 0.0);
    let flush =
        |kept: &mut Vec<Segment>, current: &mut Vec<Segment>, points: &mut Vec<(f64, f64)>| {
            if current.is_empty() {
                return;
            }
            if min_area <= 0.0 || polygon_area(points) >= min_area {
                kept.append(current);
            }
            points.clear();
        };
    let mut current: Vec<Segment> = Vec::new();
    for segment in segments {
        match segment {
            Segment::Move { x, y } => {
                if !current.is_empty() {
                    flush(&mut kept, &mut current, &mut points);
                }
                start = (*x, *y);
                points.push(start);
            }
            Segment::Line { x, y } => points.push((*x, *y)),
            Segment::Cubic {
                x1,
                y1,
                x2,
                y2,
                x,
                y,
            } => {
                let p0 = points.last().copied().unwrap_or(start);
                let p1 = (*x1, *y1);
                let p2 = (*x2, *y2);
                let p3 = (*x, *y);
                let control = [p0, p1, p2, p3];
                let (min_x, max_x) = control
                    .iter()
                    .map(|point| point.0)
                    .fold((f64::INFINITY, f64::NEG_INFINITY), |(min, max), value| {
                        (min.min(value), max.max(value))
                    });
                let (min_y, max_y) = control
                    .iter()
                    .map(|point| point.1)
                    .fold((f64::INFINITY, f64::NEG_INFINITY), |(min, max), value| {
                        (min.min(value), max.max(value))
                    });
                let scale = (max_x - min_x).max(max_y - min_y);
                flatten_cubic(
                    p0,
                    p1,
                    p2,
                    p3,
                    (scale * 1e-5).clamp(1e-7, 0.1),
                    0,
                    &mut points,
                );
            }
            Segment::Close => points.push(start),
        }
        current.push(*segment);
    }
    flush(&mut kept, &mut current, &mut points);
    kept
}

fn flatten_cubic(
    p0: (f64, f64),
    p1: (f64, f64),
    p2: (f64, f64),
    p3: (f64, f64),
    tolerance: f64,
    depth: u8,
    points: &mut Vec<(f64, f64)>,
) {
    let flatness = point_line_distance(p1, p0, p3).max(point_line_distance(p2, p0, p3));
    if flatness <= tolerance || depth >= 12 {
        points.push(p3);
        return;
    }
    let midpoint = |a: (f64, f64), b: (f64, f64)| ((a.0 + b.0) * 0.5, (a.1 + b.1) * 0.5);
    let p01 = midpoint(p0, p1);
    let p12 = midpoint(p1, p2);
    let p23 = midpoint(p2, p3);
    let p012 = midpoint(p01, p12);
    let p123 = midpoint(p12, p23);
    let split = midpoint(p012, p123);
    flatten_cubic(p0, p01, p012, split, tolerance, depth + 1, points);
    flatten_cubic(split, p123, p23, p3, tolerance, depth + 1, points);
}

fn point_line_distance(point: (f64, f64), start: (f64, f64), end: (f64, f64)) -> f64 {
    let dx = end.0 - start.0;
    let dy = end.1 - start.1;
    let length = dx.hypot(dy);
    if length <= f64::EPSILON {
        return (point.0 - start.0).hypot(point.1 - start.1);
    }
    ((dy * point.0 - dx * point.1 + end.0 * start.1 - end.1 * start.0).abs()) / length
}

fn polygon_area(points: &[(f64, f64)]) -> f64 {
    let mut sum = 0.0;
    for (index, (x, y)) in points.iter().enumerate() {
        let (nx, ny) = points[(index + 1) % points.len()];
        sum += x * ny - nx * y;
    }
    (sum / 2.0).abs()
}

fn emit_segments(segments: &[Segment], precision: u8) -> String {
    let round = |value: f64| match precision {
        1 => (value * 10.0).round() / 10.0,
        2 => value.round(),
        _ => value,
    };
    let number = |value: f64| format_number(round(value));
    let mut out = String::new();
    for segment in segments {
        match segment {
            Segment::Move { x, y } => out.push_str(&format!("M{} {}", number(*x), number(*y))),
            Segment::Line { x, y } => out.push_str(&format!("L{} {}", number(*x), number(*y))),
            Segment::Cubic {
                x1,
                y1,
                x2,
                y2,
                x,
                y,
            } => out.push_str(&format!(
                "C{} {} {} {} {} {}",
                number(*x1),
                number(*y1),
                number(*x2),
                number(*y2),
                number(*x),
                number(*y)
            )),
            Segment::Close => out.push('Z'),
        }
    }
    out
}

fn replace_attribute(tag: &str, name: &str, value: &str) -> String {
    let needle = format!("{name}=\"");
    let Some(index) = tag.find(&needle) else {
        return tag.to_string();
    };
    let start = index + needle.len();
    let Some(offset) = tag[start..].find('"') else {
        return tag.to_string();
    };
    let end = start + offset;
    format!("{}{}=\"{value}\"{}", &tag[..index], name, &tag[end + 1..])
}

pub(crate) fn map_path_data(svg: &str, mut map: impl FnMut(&str) -> Option<String>) -> String {
    let mut out = String::with_capacity(svg.len());
    let mut rest = svg;
    while let Some(start) = rest.find("<path") {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let end = rest.find('>').map(|at| at + 1).unwrap_or(rest.len());
        let tag = &rest[..end];
        rest = &rest[end..];
        let Some((_, data)) = attributes(tag).into_iter().find(|(key, _)| *key == "d") else {
            out.push_str(tag);
            continue;
        };
        if let Some(updated) = map(data) {
            out.push_str(&replace_attribute(tag, "d", &updated));
        } else {
            out.push_str(tag);
        }
    }
    out.push_str(rest);
    out
}

/// Recolor paths so the document uses at most `count` distinct fills. Fills
/// covering the most path data survive; the rest snap to the nearest survivor.
/// This keeps VTracer's own palette from exceeding the requested color count.
pub fn limit_fills(svg: &str, count: usize) -> String {
    if count == 0 {
        return svg.to_string();
    }
    let mut weights: std::collections::HashMap<[u8; 3], usize> = std::collections::HashMap::new();
    let mut rest = svg;
    while let Some(start) = rest.find("<path") {
        rest = &rest[start..];
        let end = rest
            .find("/>")
            .map(|at| at + 2)
            .or_else(|| rest.find('>').map(|at| at + 1))
            .unwrap_or(rest.len());
        let tag = &rest[..end];
        let color = attributes(tag)
            .iter()
            .find(|(key, _)| *key == "fill")
            .and_then(|(_, value)| parse_color(value));
        if let Some(color) = color {
            let length = attributes(tag)
                .iter()
                .find(|(key, _)| *key == "d")
                .map(|(_, value)| value.len())
                .unwrap_or(1);
            *weights.entry(color).or_default() += length.max(1);
        }
        rest = &rest[end..];
    }
    if weights.len() <= count {
        return svg.to_string();
    }
    let mut ranked: Vec<([u8; 3], usize)> = weights.into_iter().collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let kept: Vec<[u8; 3]> = ranked
        .into_iter()
        .take(count)
        .map(|entry| entry.0)
        .collect();
    map_path_fills(svg, |color| {
        if kept.contains(&color) {
            Some(color)
        } else {
            Some(nearest_color(color, &kept))
        }
    })
}

fn nearest_color(color: [u8; 3], palette: &[[u8; 3]]) -> [u8; 3] {
    palette
        .iter()
        .copied()
        .min_by_key(|candidate| {
            let dr = color[0] as i32 - candidate[0] as i32;
            let dg = color[1] as i32 - candidate[1] as i32;
            let db = color[2] as i32 - candidate[2] as i32;
            dr * dr + dg * dg + db * db
        })
        .unwrap_or(color)
}

/// Byte ranges of internal vertical fade-mask `<linearGradient id="fade-...">`
/// blocks so color-layer extraction and editing leave alpha masks intact.
pub(crate) fn fade_gradient_ranges(svg: &str) -> Vec<(usize, usize)> {
    let mut ranges = Vec::new();
    let mut offset = 0usize;
    while let Some(rel) = svg[offset..].find("<linearGradient") {
        let start = offset + rel;
        let open_end = match svg[start..].find('>') {
            Some(at) => start + at + 1,
            None => break,
        };
        let open_tag = &svg[start..open_end];
        let is_fade = attributes(open_tag)
            .iter()
            .find(|(k, _)| *k == "id")
            .is_some_and(|(_, v)| v.starts_with("fade-"));
        let close_end = match svg[open_end..].find("</linearGradient>") {
            Some(at) => open_end + at + "</linearGradient>".len(),
            None => open_end,
        };
        if is_fade {
            ranges.push((start, close_end));
        }
        offset = close_end;
    }
    ranges
}

/// Rewrite `<path>` fills through `map`: `Some(color)` recolors, `None` drops
/// the path. Everything else in the document is kept as is.
pub fn map_path_fills(svg: &str, map: impl Fn([u8; 3]) -> Option<[u8; 3]>) -> String {
    let fade_ranges = fade_gradient_ranges(svg);
    let mut out = String::with_capacity(svg.len());
    let mut rest = svg;
    let mut cursor = 0usize;
    while let Some(start) = ["<path", "<stop", "<rect"]
        .into_iter()
        .filter_map(|needle| rest.find(needle))
        .min()
    {
        out.push_str(&rest[..start]);
        cursor += start;
        rest = &rest[start..];
        let end = rest
            .find("/>")
            .map(|at| at + 2)
            .or_else(|| rest.find('>').map(|at| at + 1))
            .unwrap_or(rest.len());
        let tag = &rest[..end];
        let is_stop = tag.starts_with("<stop");
        if is_stop && fade_ranges.iter().any(|&(s, e)| cursor >= s && cursor < e) {
            out.push_str(tag);
            cursor += end;
            rest = &rest[end..];
            continue;
        }
        let attr = if is_stop { "stop-color" } else { "fill" };
        let raw_value = attributes(tag)
            .iter()
            .find(|(key, _)| *key == attr)
            .map(|(_, value)| *value);
        // Preserve gradient fill references such as fill="url(#...)".
        if !is_stop && raw_value.is_some_and(|v| v.trim_start().starts_with("url(")) {
            out.push_str(tag);
            cursor += end;
            rest = &rest[end..];
            continue;
        }
        let color = raw_value.and_then(parse_color);
        match color {
            Some(from) => {
                if let Some(to) = map(from) {
                    out.push_str(&replace_attribute(
                        tag,
                        attr,
                        &format!("#{:02x}{:02x}{:02x}", to[0], to[1], to[2]),
                    ));
                }
            }
            None => out.push_str(tag),
        }
        cursor += end;
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

/// Compact redundant SVG elements after color merges or removals:
/// 1. Collapses redundant gradient `<stop>` runs, converts uniform gradients
///    to solid `fill="#rrggbb"`, deduplicates identical gradients, removes
///    redundant consecutive masked `<rect>` layers, and prunes unreferenced
///    `<mask>`/`<linearGradient>`/`<radialGradient>` definitions and empty `<defs>`.
/// 2. Merges adjacent `<path>` elements sharing the same `fill` and attributes.
pub fn compact_adjacent_fills(svg: &str) -> String {
    let gradient_compacted = compact_gradients(svg);
    compact_adjacent_paths(&gradient_compacted)
}

fn compact_gradients(svg: &str) -> String {
    if !svg.contains("<linearGradient") && !svg.contains("<radialGradient") {
        return svg.to_string();
    }
    use std::collections::{HashMap, HashSet};

    let mut solid_fills: HashMap<String, String> = HashMap::new();
    let mut removed_ids: HashSet<String> = HashSet::new();
    let mut aliases: HashMap<String, String> = HashMap::new();
    let mut seen_defs: HashMap<(String, String, String), String> = HashMap::new();

    // Pass 1: Compact stops inside each gradient, collapse solid gradients,
    // drop empty gradients, and deduplicate identical gradient definitions.
    let mut pass1 = String::with_capacity(svg.len());
    let mut rest = svg;
    while let Some((start, tag_name, close_tag)) = [
        ("<linearGradient", "linearGradient", "</linearGradient>"),
        ("<radialGradient", "radialGradient", "</radialGradient>"),
    ]
    .into_iter()
    .filter_map(|(open, name, close)| rest.find(open).map(|at| (at, name, close)))
    .min_by_key(|(at, _, _)| *at)
    {
        pass1.push_str(&rest[..start]);
        rest = &rest[start..];
        let Some(open_end_rel) = rest.find('>') else {
            pass1.push_str(rest);
            rest = "";
            break;
        };
        let open_tag = &rest[..=open_end_rel];
        let after_open = &rest[open_end_rel + 1..];
        let Some(close_rel) = after_open.find(close_tag) else {
            pass1.push_str(rest);
            rest = "";
            break;
        };
        let body = &after_open[..close_rel];
        let full_end = open_end_rel + 1 + close_rel + close_tag.len();
        let full_block = &rest[..full_end];
        rest = &rest[full_end..];

        let attrs = attributes(open_tag);
        let id = attrs
            .iter()
            .find(|(k, _)| *k == "id")
            .map(|(_, v)| v.to_string());
        let Some(id) = id else {
            pass1.push_str(full_block);
            continue;
        };
        if id.starts_with("fade-") {
            pass1.push_str(full_block);
            continue;
        }

        // Parse <stop .../> tags inside this gradient.
        let mut stops: Vec<(&str, Option<String>, Option<String>)> = Vec::new();
        let mut b = body;
        while let Some(s) = b.find("<stop") {
            b = &b[s..];
            let e = b
                .find("/>")
                .map(|at| at + 2)
                .or_else(|| b.find('>').map(|at| at + 1))
                .unwrap_or(b.len());
            let stop_tag = &b[..e];
            let sattrs = attributes(stop_tag);
            let sc = sattrs
                .iter()
                .find(|(k, _)| *k == "stop-color")
                .map(|(_, v)| v.trim().to_ascii_lowercase());
            let so = sattrs
                .iter()
                .find(|(k, _)| *k == "stop-opacity")
                .map(|(_, v)| v.trim().to_string());
            stops.push((stop_tag, sc, so));
            b = &b[e..];
        }

        if stops.is_empty() {
            removed_ids.insert(id);
            continue;
        }

        // If every stop has the same color and opaque/absent stop-opacity,
        // collapse this gradient to a solid fill.
        let first_color = stops[0].1.clone();
        let all_same_solid = first_color.is_some()
            && stops.iter().all(|(_, sc, so)| {
                *sc == first_color && so.as_deref().is_none_or(|v| v == "1" || v == "1.0")
            });
        if all_same_solid {
            if let Some(hex) = first_color {
                solid_fills.insert(id, hex);
                continue;
            }
        }

        // Drop middle stops in runs of 3+ identical (color, opacity) stops.
        let mut compacted_body = String::with_capacity(body.len());
        for i in 0..stops.len() {
            let keep = i == 0
                || i + 1 == stops.len()
                || stops[i].1 != stops[i - 1].1
                || stops[i].2 != stops[i - 1].2
                || stops[i].1 != stops[i + 1].1
                || stops[i].2 != stops[i + 1].2;
            if keep {
                compacted_body.push_str(stops[i].0);
            }
        }

        // Deduplicate identical gradients by (tag, non-id attrs, compacted stops).
        let mut non_id_attrs: Vec<(&str, &str)> =
            attrs.into_iter().filter(|(k, _)| *k != "id").collect();
        non_id_attrs.sort_unstable();
        let attr_key = non_id_attrs
            .into_iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join(";");
        let dedup_key = (tag_name.to_string(), attr_key, compacted_body.clone());
        if let Some(canon_id) = seen_defs.get(&dedup_key) {
            aliases.insert(id, canon_id.clone());
            continue;
        }
        seen_defs.insert(dedup_key, id);
        pass1.push_str(open_tag);
        pass1.push_str(&compacted_body);
        pass1.push_str(close_tag);
    }
    pass1.push_str(rest);

    // Pass 2: Rewrite <rect> fills outside <defs>/<mask> and drop empty or
    // redundant consecutive masked <rect> layers that paint the same fill.
    let mut pass2 = String::with_capacity(pass1.len());
    let defs_end = pass1
        .find("</defs>")
        .map(|at| at + "</defs>".len())
        .unwrap_or(0);
    pass2.push_str(&pass1[..defs_end]);
    let mut body_rest = &pass1[defs_end..];
    let mut last_rect_fill: Option<String> = None;
    while let Some(start) = body_rest.find("<rect") {
        let prefix = &body_rest[..start];
        if !prefix.trim().is_empty() {
            last_rect_fill = None;
        }
        pass2.push_str(prefix);
        body_rest = &body_rest[start..];
        let end = body_rest
            .find("/>")
            .map(|at| at + 2)
            .or_else(|| body_rest.find('>').map(|at| at + 1))
            .unwrap_or(body_rest.len());
        let tag = &body_rest[..end];
        body_rest = &body_rest[end..];

        let attrs = attributes(tag);
        let fill_raw = attrs.iter().find(|(k, _)| *k == "fill").map(|(_, v)| *v);
        let has_mask = attrs.iter().any(|(k, _)| *k == "mask");
        let mut updated_tag = tag.to_string();
        let mut effective_fill = fill_raw.map(|v| v.trim().to_string());
        if let Some(fill) = fill_raw {
            if let Some(url_id) = extract_url_id(fill) {
                if removed_ids.contains(url_id) {
                    continue;
                } else if let Some(solid) = solid_fills.get(url_id) {
                    updated_tag = replace_attribute(&updated_tag, "fill", solid);
                    effective_fill = Some(solid.clone());
                } else if let Some(canon) = aliases.get(url_id) {
                    let target = format!("url(#{canon})");
                    updated_tag = replace_attribute(&updated_tag, "fill", &target);
                    effective_fill = Some(target);
                }
            }
        }
        if has_mask && effective_fill.is_some() && effective_fill == last_rect_fill {
            // Painting the exact same fill on top of itself through a fade mask is a no-op.
            continue;
        }
        last_rect_fill = effective_fill;
        pass2.push_str(&updated_tag);
    }
    pass2.push_str(body_rest);

    // Pass 3: Prune unreferenced <mask> blocks, then unreferenced gradients,
    // and remove an empty <defs></defs> wrapper.
    let pass3 = prune_unreferenced_block(&pass2, "<mask", "</mask>");
    let pass4 = prune_unreferenced_block(&pass3, "<linearGradient", "</linearGradient>");
    let pass5 = prune_unreferenced_block(&pass4, "<radialGradient", "</radialGradient>");
    remove_empty_defs(&pass5)
}

fn extract_url_id(value: &str) -> Option<&str> {
    value
        .trim()
        .strip_prefix("url(#")
        .and_then(|s| s.strip_suffix(')'))
}

fn prune_unreferenced_block(svg: &str, open_prefix: &str, close_tag: &str) -> String {
    let mut out = String::with_capacity(svg.len());
    let mut rest = svg;
    while let Some(start) = rest.find(open_prefix) {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let Some(open_end) = rest.find('>') else {
            out.push_str(rest);
            rest = "";
            break;
        };
        let open_tag = &rest[..=open_end];
        let after_open = &rest[open_end + 1..];
        let Some(close_rel) = after_open.find(close_tag) else {
            out.push_str(rest);
            rest = "";
            break;
        };
        let full_end = open_end + 1 + close_rel + close_tag.len();
        let block = &rest[..full_end];
        rest = &rest[full_end..];
        let id = attributes(open_tag)
            .iter()
            .find(|(k, _)| *k == "id")
            .map(|(_, v)| *v);
        if let Some(id) = id {
            let needle = format!("url(#{id})");
            if !svg.contains(&needle) {
                continue;
            }
        }
        out.push_str(block);
    }
    out.push_str(rest);
    out
}

fn remove_empty_defs(svg: &str) -> String {
    let Some(start) = svg.find("<defs>") else {
        return svg.to_string();
    };
    let after = start + "<defs>".len();
    let Some(end_rel) = svg[after..].find("</defs>") else {
        return svg.to_string();
    };
    if svg[after..after + end_rel].trim().is_empty() {
        let mut out = String::with_capacity(svg.len());
        out.push_str(&svg[..start]);
        out.push_str(&svg[after + end_rel + "</defs>".len()..]);
        out
    } else {
        svg.to_string()
    }
}

fn compact_adjacent_paths(svg: &str) -> String {
    let mut out = String::with_capacity(svg.len());
    let mut rest = svg;
    let mut pending_key: Option<(String, String)> = None;
    let mut pending_d = String::new();

    let flush = |out: &mut String, key: &mut Option<(String, String)>, d: &mut String| {
        if let Some((hex, extra)) = key.take() {
            out.push_str("<path d=\"");
            out.push_str(d);
            out.push_str("\" fill=\"");
            out.push_str(&hex);
            out.push('"');
            if !extra.is_empty() {
                out.push(' ');
                out.push_str(&extra);
            }
            out.push_str("/>");
            d.clear();
        }
    };

    while let Some(start) = rest.find("<path") {
        let prefix = &rest[..start];
        if !prefix.trim().is_empty() {
            flush(&mut out, &mut pending_key, &mut pending_d);
            out.push_str(prefix);
        } else if pending_key.is_none() {
            out.push_str(prefix);
        }
        rest = &rest[start..];
        let end = rest
            .find("/>")
            .map(|at| at + 2)
            .or_else(|| rest.find('>').map(|at| at + 1))
            .unwrap_or(rest.len());
        let tag = &rest[..end];
        let attrs = attributes(tag);
        if tag.ends_with("/>") {
            let d_val = attrs.iter().find(|(k, _)| *k == "d").map(|(_, v)| *v);
            let fill_val = attrs.iter().find(|(k, _)| *k == "fill").map(|(_, v)| *v);
            if let (Some(d_val), Some(fill_val)) = (d_val, fill_val) {
                let extra = attrs
                    .iter()
                    .filter(|(k, _)| *k != "d" && *k != "fill")
                    .map(|(k, v)| format!("{k}=\"{v}\""))
                    .collect::<Vec<_>>()
                    .join(" ");
                let key = (fill_val.to_string(), extra);
                if pending_key.as_ref() == Some(&key) {
                    if !pending_d.is_empty() && !d_val.is_empty() {
                        pending_d.push(' ');
                    }
                    pending_d.push_str(d_val);
                } else {
                    flush(&mut out, &mut pending_key, &mut pending_d);
                    pending_key = Some(key);
                    pending_d.push_str(d_val);
                }
                rest = &rest[end..];
                continue;
            }
        }
        flush(&mut out, &mut pending_key, &mut pending_d);
        out.push_str(tag);
        rest = &rest[end..];
    }
    flush(&mut out, &mut pending_key, &mut pending_d);
    out.push_str(rest);
    out
}

/// Automatically merge the perceptually closest color layers and compact
/// redundant SVG elements (gradient stops, solid gradients, duplicate masks,
/// and adjacent paths). Returns `(compacted_svg, before_count, after_count)`.
pub fn auto_simplify_colors(svg: &str) -> (String, usize, usize) {
    let colors = crate::edit::unique_fills(svg);
    let before = colors.len();
    if before <= 2 {
        let compacted = compact_adjacent_fills(svg);
        return (compacted, before, before);
    }
    let target = if before > 16 {
        (before / 2).clamp(6, 12)
    } else if before > 6 {
        (before * 2 / 3).max(4)
    } else {
        (before - 1).max(2)
    };
    let mut clusters: Vec<([u8; 3], Vec<[u8; 3]>)> =
        colors.into_iter().map(|c| (c, vec![c])).collect();
    while clusters.len() > target {
        let mut best_pair = (0usize, 1usize);
        let mut best_dist = i64::MAX;
        for (i, cluster_a) in clusters.iter().enumerate() {
            let a = cluster_a.0;
            for (j, cluster_b) in clusters.iter().enumerate().skip(i + 1) {
                let b = cluster_b.0;
                let dr = a[0] as i64 - b[0] as i64;
                let dg = a[1] as i64 - b[1] as i64;
                let db = a[2] as i64 - b[2] as i64;
                let dist = 2 * dr * dr + 4 * dg * dg + 3 * db * db;
                if dist < best_dist {
                    best_dist = dist;
                    best_pair = (i, j);
                }
            }
        }
        let (keep, drop_idx) = best_pair;
        let removed = clusters.remove(drop_idx);
        clusters[keep].1.extend(removed.1);
    }
    let mut remap: std::collections::HashMap<[u8; 3], [u8; 3]> = std::collections::HashMap::new();
    for (rep, members) in clusters {
        for member in members {
            remap.insert(member, rep);
        }
    }
    let mapped = map_path_fills(svg, |c| Some(*remap.get(&c).unwrap_or(&c)));
    let compacted = compact_adjacent_fills(&mapped);
    let after = crate::edit::unique_fills(&compacted).len();
    (compacted, before, after)
}

/// Every `<path>` `d` attribute in document order, regardless of fill.
pub fn path_data(svg: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = svg;
    while let Some(start) = rest.find("<path") {
        rest = &rest[start..];
        let end = rest.find('>').map(|at| at + 1).unwrap_or(rest.len());
        let tag = &rest[..end];
        if let Some((_, value)) = attributes(tag).iter().find(|(key, _)| *key == "d") {
            out.push(value.to_string());
        }
        rest = &rest[end..];
    }
    out
}

#[derive(Debug, Clone, PartialEq)]
pub struct SvgPath {
    pub d: String,
    pub fill: [u8; 3],
}

pub(crate) fn attributes(tag: &str) -> Vec<(&str, &str)> {
    let bytes = tag.as_bytes();
    let mut index = tag.find("<path").map(|at| at + 5).unwrap_or(0);
    let mut out = Vec::new();
    while index < bytes.len() {
        while index < bytes.len() && (bytes[index] as char).is_ascii_whitespace() {
            index += 1;
        }
        let name_start = index;
        while index < bytes.len()
            && !(bytes[index] as char).is_ascii_whitespace()
            && bytes[index] != b'='
            && bytes[index] != b'>'
            && bytes[index] != b'/'
        {
            index += 1;
        }
        if name_start == index {
            index += 1;
            continue;
        }
        let name = &tag[name_start..index];
        while index < bytes.len() && (bytes[index] as char).is_ascii_whitespace() {
            index += 1;
        }
        if index >= bytes.len() || bytes[index] != b'=' {
            continue;
        }
        index += 1;
        while index < bytes.len() && (bytes[index] as char).is_ascii_whitespace() {
            index += 1;
        }
        if index >= bytes.len() || (bytes[index] != b'"' && bytes[index] != b'\'') {
            continue;
        }
        let quote = bytes[index];
        index += 1;
        let value_start = index;
        while index < bytes.len() && bytes[index] != quote {
            index += 1;
        }
        out.push((name, &tag[value_start..index]));
        index += 1;
    }
    out
}

pub fn parse_color(value: &str) -> Option<[u8; 3]> {
    let value = value.trim();
    if value.eq_ignore_ascii_case("none") || value.eq_ignore_ascii_case("transparent") {
        return None;
    }
    if let Some(hex) = value.strip_prefix('#') {
        let digits: Vec<u8> = hex
            .chars()
            .map(|ch| ch.to_digit(16).map(|digit| digit as u8))
            .collect::<Option<_>>()?;
        return match digits.len() {
            3 => Some([digits[0] * 17, digits[1] * 17, digits[2] * 17]),
            4 => Some([digits[0] * 17, digits[1] * 17, digits[2] * 17]),
            6 => Some([
                digits[0] * 16 + digits[1],
                digits[2] * 16 + digits[3],
                digits[4] * 16 + digits[5],
            ]),
            8 => Some([
                digits[0] * 16 + digits[1],
                digits[2] * 16 + digits[3],
                digits[4] * 16 + digits[5],
            ]),
            _ => None,
        };
    }
    if let Some(inner) = value
        .strip_prefix("rgb(")
        .or_else(|| value.strip_prefix("rgba("))
        .and_then(|rest| rest.strip_suffix(')'))
    {
        let channels: Vec<u8> = inner
            .split([',', ' '])
            .filter(|part| !part.is_empty())
            .filter_map(|part| part.trim().parse::<f64>().ok())
            .map(|channel| channel.clamp(0.0, 255.0) as u8)
            .collect();
        if channels.len() >= 3 {
            return Some([channels[0], channels[1], channels[2]]);
        }
        return None;
    }
    match value.to_ascii_lowercase().as_str() {
        "black" => Some([0, 0, 0]),
        "white" => Some([255, 255, 255]),
        "red" => Some([255, 0, 0]),
        "green" => Some([0, 128, 0]),
        "blue" => Some([0, 0, 255]),
        "gray" | "grey" => Some([128, 128, 128]),
        _ => None,
    }
}

/// Every visible filled `<path>` in an SVG document, in document order.
pub fn collect_paths(svg: &str) -> Vec<SvgPath> {
    let mut out = Vec::new();
    let mut rest = svg;
    while let Some(start) = rest.find("<path") {
        rest = &rest[start..];
        let end = rest.find('>').map(|at| at + 1).unwrap_or(rest.len());
        let tag = &rest[..end];
        let attrs = attributes(tag);
        let get = |name: &str| {
            attrs
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| *value)
        };
        let opacity = get("opacity")
            .and_then(|value| value.parse::<f64>().ok())
            .unwrap_or(1.0);
        if opacity > 0.0 {
            if let Some(d) = get("d") {
                if !d.trim().is_empty() {
                    let fill = match get("fill") {
                        Some(value) => match parse_color(value) {
                            Some(color) => color,
                            None => {
                                rest = &rest[end..];
                                continue;
                            }
                        },
                        None => [0, 0, 0],
                    };
                    out.push(SvgPath {
                        d: d.to_string(),
                        fill,
                    });
                }
            }
        }
        rest = &rest[end..];
    }
    out
}

pub fn dimensions(svg: &str) -> (f64, f64) {
    let root_end = svg.find('>').unwrap_or(svg.len());
    let root = &svg[..root_end];
    let normalized = root.replacen("<svg", "<path", 1);
    let attrs = attributes(&normalized);
    let get = |name: &str| {
        attrs
            .iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| *value)
    };
    if let Some(view_box) = get("viewBox") {
        let values: Vec<f64> = view_box
            .split([' ', ',', '\t', '\n'])
            .filter(|part| !part.is_empty())
            .filter_map(|part| part.parse().ok())
            .collect();
        if values.len() == 4 && values[2] > 0.0 && values[3] > 0.0 {
            return (values[2], values[3]);
        }
    }
    let parse_length = |value: Option<&str>| {
        value
            .map(|text| {
                text.trim_end_matches(|ch: char| ch.is_ascii_alphabetic() || ch == '%')
                    .parse::<f64>()
                    .unwrap_or(0.0)
            })
            .filter(|number| *number > 0.0)
    };
    (
        parse_length(get("width")).unwrap_or(1000.0),
        parse_length(get("height")).unwrap_or(1000.0),
    )
}

/// Live post-processing pass on traced `<path>` elements: Ramer-Douglas-Peucker
/// simplification on line runs (`simplify_tolerance > 0.0`) and Chaikin-style
/// corner rounding (`smooth_strength` in `1..=10`) into cubic Beziers.
///
/// `precision` is the number of decimal places kept in emitted coordinates
/// (0 = full precision). Callers that already rounded their input (e.g.
/// `clean_paths`) pass the same precision so post-processing does not
/// re-round to integers.
pub fn post_process_paths(
    svg: &str,
    simplify_tolerance: f64,
    smooth_strength: u8,
    precision: u8,
) -> String {
    if simplify_tolerance <= 0.0 && smooth_strength == 0 {
        return svg.to_string();
    }
    let mut out = String::with_capacity(svg.len());
    let mut rest = svg;
    while let Some(start) = rest.find("<path") {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let end = rest.find('>').map(|at| at + 1).unwrap_or(rest.len());
        let tag = &rest[..end];
        rest = &rest[end..];
        let Some((_, d)) = attributes(tag).into_iter().find(|(k, _)| *k == "d") else {
            out.push_str(tag);
            continue;
        };
        let Ok(segments) = parse_path(d) else {
            out.push_str(tag);
            continue;
        };
        let mut updated = segments;
        if simplify_tolerance > 0.0 {
            updated = simplify_segments(&updated, simplify_tolerance);
        }
        if smooth_strength > 0 {
            updated = smooth_segments(&updated, smooth_strength.min(10));
        }
        let text = emit_segments(&updated, precision);
        out.push_str(&replace_attribute(tag, "d", &text));
    }
    out.push_str(rest);
    out
}

fn perp_distance(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    let len_sq = dx * dx + dy * dy;
    if len_sq <= 1e-12 {
        return (p.0 - a.0).hypot(p.1 - a.1);
    }
    ((dy * p.0 - dx * p.1 + b.0 * a.1 - b.1 * a.0).abs()) / len_sq.sqrt()
}

fn rdp(points: &[(f64, f64)], tol: f64) -> Vec<(f64, f64)> {
    if points.len() <= 2 {
        return points.to_vec();
    }
    let first = points[0];
    let last = *points.last().unwrap();
    let mut max_d = -1.0f64;
    let mut max_i = 0usize;
    for (i, p) in points.iter().enumerate().skip(1).take(points.len() - 2) {
        let d = perp_distance(*p, first, last);
        if d > max_d {
            max_d = d;
            max_i = i;
        }
    }
    if max_d > tol {
        let mut left = rdp(&points[..=max_i], tol);
        let right = rdp(&points[max_i..], tol);
        left.pop();
        left.extend(right);
        left
    } else {
        vec![first, last]
    }
}

fn simplify_segments(segments: &[Segment], tol: f64) -> Vec<Segment> {
    let mut out = Vec::with_capacity(segments.len());
    let mut line_run: Vec<(f64, f64)> = Vec::new();
    let flush = |run: &mut Vec<(f64, f64)>, dest: &mut Vec<Segment>| {
        if run.len() >= 3 {
            let kept = rdp(run, tol);
            for p in kept.into_iter().skip(1) {
                dest.push(Segment::Line { x: p.0, y: p.1 });
            }
        } else {
            for p in run.iter().skip(1) {
                dest.push(Segment::Line { x: p.0, y: p.1 });
            }
        }
        run.clear();
    };
    for seg in segments {
        match *seg {
            Segment::Move { x, y } => {
                flush(&mut line_run, &mut out);
                out.push(Segment::Move { x, y });
                line_run.push((x, y));
            }
            Segment::Line { x, y } => {
                if line_run.is_empty() {
                    out.push(Segment::Line { x, y });
                }
                line_run.push((x, y));
            }
            Segment::Cubic {
                x1,
                y1,
                x2,
                y2,
                x,
                y,
            } => {
                flush(&mut line_run, &mut out);
                out.push(Segment::Cubic {
                    x1,
                    y1,
                    x2,
                    y2,
                    x,
                    y,
                });
                line_run.push((x, y));
            }
            Segment::Close => {
                flush(&mut line_run, &mut out);
                out.push(Segment::Close);
            }
        }
    }
    flush(&mut line_run, &mut out);
    out
}

fn smooth_segments(segments: &[Segment], strength: u8) -> Vec<Segment> {
    // Pull factor in (0.045..=0.45): rounds sharp line corners into cubic Beziers.
    let t = (strength as f64 * 0.045).clamp(0.0, 0.45);
    let mut out = Vec::with_capacity(segments.len());
    let mut run: Vec<(f64, f64)> = Vec::new();
    let flush = |pts: &mut Vec<(f64, f64)>, closed: bool, dest: &mut Vec<Segment>| {
        if pts.len() >= 3 {
            let n = pts.len();
            if closed {
                let first_in = (
                    pts[0].0 + (pts[n - 1].0 - pts[0].0) * t,
                    pts[0].1 + (pts[n - 1].1 - pts[0].1) * t,
                );
                dest.push(Segment::Move {
                    x: first_in.0,
                    y: first_in.1,
                });
                for i in 0..n {
                    let prev = pts[(i + n - 1) % n];
                    let curr = pts[i];
                    let next = pts[(i + 1) % n];
                    let entry = (
                        curr.0 + (prev.0 - curr.0) * t,
                        curr.1 + (prev.1 - curr.1) * t,
                    );
                    let exit = (
                        curr.0 + (next.0 - curr.0) * t,
                        curr.1 + (next.1 - curr.1) * t,
                    );
                    if i > 0 {
                        dest.push(Segment::Line {
                            x: entry.0,
                            y: entry.1,
                        });
                    }
                    dest.push(Segment::Cubic {
                        x1: curr.0,
                        y1: curr.1,
                        x2: curr.0,
                        y2: curr.1,
                        x: exit.0,
                        y: exit.1,
                    });
                }
                dest.push(Segment::Close);
            } else {
                dest.push(Segment::Move {
                    x: pts[0].0,
                    y: pts[0].1,
                });
                for i in 1..(n - 1) {
                    let prev = pts[i - 1];
                    let curr = pts[i];
                    let next = pts[i + 1];
                    let entry = (
                        curr.0 + (prev.0 - curr.0) * t,
                        curr.1 + (prev.1 - curr.1) * t,
                    );
                    let exit = (
                        curr.0 + (next.0 - curr.0) * t,
                        curr.1 + (next.1 - curr.1) * t,
                    );
                    dest.push(Segment::Line {
                        x: entry.0,
                        y: entry.1,
                    });
                    dest.push(Segment::Cubic {
                        x1: curr.0,
                        y1: curr.1,
                        x2: curr.0,
                        y2: curr.1,
                        x: exit.0,
                        y: exit.1,
                    });
                }
                dest.push(Segment::Line {
                    x: pts[n - 1].0,
                    y: pts[n - 1].1,
                });
            }
        } else if !pts.is_empty() {
            dest.push(Segment::Move {
                x: pts[0].0,
                y: pts[0].1,
            });
            for p in pts.iter().skip(1) {
                dest.push(Segment::Line { x: p.0, y: p.1 });
            }
            if closed {
                dest.push(Segment::Close);
            }
        }
        pts.clear();
    };
    for seg in segments {
        match *seg {
            Segment::Move { x, y } => {
                flush(&mut run, false, &mut out);
                run.push((x, y));
            }
            Segment::Line { x, y } => {
                run.push((x, y));
            }
            Segment::Cubic {
                x1,
                y1,
                x2,
                y2,
                x,
                y,
            } => {
                flush(&mut run, false, &mut out);
                out.push(Segment::Cubic {
                    x1,
                    y1,
                    x2,
                    y2,
                    x,
                    y,
                });
            }
            Segment::Close => {
                flush(&mut run, true, &mut out);
            }
        }
    }
    flush(&mut run, false, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_incomplete_commands_and_reads_empty_input() {
        assert_eq!(parse_path("").unwrap(), Vec::new());
        assert!(parse_path("M 1").is_err());
    }

    #[test]
    fn parses_named_and_rgba_colors() {
        assert_eq!(parse_color("#f00f"), Some([255, 0, 0]));
        assert_eq!(parse_color("#ff000080"), Some([255, 0, 0]));
        assert_eq!(parse_color("red"), Some([255, 0, 0]));
        assert_eq!(parse_color("gray"), Some([128, 128, 128]));
        assert_eq!(parse_color("rgba(1, 2, 3, 0.5)"), Some([1, 2, 3]));
        assert_eq!(parse_color("rgb(1 2)"), None);
        assert_eq!(parse_color("transparent"), None);
    }

    #[test]
    fn collects_only_visible_filled_paths() {
        let svg = r##"<svg><path d="M0 0" fill="#ff0000"/><path d="M1 1" fill="none"/><path d="M2 2" opacity="0"/><path d="M3 3"/></svg>"##;
        let paths = collect_paths(svg);
        assert_eq!(paths.len(), 2);
        assert_eq!(paths[1].fill, [0, 0, 0]);
    }

    #[test]
    fn falls_back_to_width_and_height_without_a_viewbox() {
        assert_eq!(
            dimensions(r#"<svg width="12" height="34"></svg>"#),
            (12.0, 34.0)
        );
        assert_eq!(
            dimensions(r#"<svg viewBox="0 0 5 6" width="99" height="99"></svg>"#),
            (5.0, 6.0)
        );
    }

    #[test]
    fn parses_short_hex_and_rgb_colors() {
        assert_eq!(parse_color("#f00"), Some([255, 0, 0]));
        assert_eq!(parse_color("rgb(10, 20, 30)"), Some([10, 20, 30]));
        assert_eq!(parse_color("none"), None);
        assert_eq!(parse_color("#xyz"), None);
    }

    #[test]
    fn formats_edge_numbers() {
        assert_eq!(format_number(-0.0001), "0");
        assert_eq!(format_number(1.2300), "1.23");
        assert_eq!(format_number(-2.5), "-2.5");
    }

    #[test]
    fn parses_absolute_and_relative_commands() {
        let segments = parse_path("M10 10 h 5 v 5 l -5 0 z").unwrap();
        assert_eq!(segments[0], Segment::Move { x: 10.0, y: 10.0 });
        assert_eq!(segments[1], Segment::Line { x: 15.0, y: 10.0 });
        assert_eq!(segments[2], Segment::Line { x: 15.0, y: 15.0 });
        assert_eq!(segments[3], Segment::Line { x: 10.0, y: 15.0 });
        assert_eq!(segments[4], Segment::Close);
    }

    #[test]
    fn parses_relative_and_smooth_commands() {
        let segments =
            parse_path("m 10 10 c 1 1 2 2 3 3 s 1 1 2 2 q 1 1 2 2 t 3 3 h 5 v 5 l 1 1 z").unwrap();
        assert!(segments
            .iter()
            .any(|segment| matches!(segment, Segment::Close)));
        assert!(segments.len() >= 8);
        let horizontal = parse_path("M0 0 h 5 v 5 H 2 V 2").unwrap();
        assert_eq!(horizontal.len(), 5);
    }

    #[test]
    fn parses_exponent_notation() {
        assert!(parse_path("M1e999 2").is_err());
        let segments = parse_path("M1e2 2E-1 L3e+2 4").unwrap();
        assert_eq!(segments[0], Segment::Move { x: 100.0, y: 0.2 });
        assert_eq!(segments[1], Segment::Line { x: 300.0, y: 4.0 });
    }

    #[test]
    fn rejects_unsupported_commands_and_missing_ones() {
        assert!(parse_path("1 2").is_err());
        assert!(parse_path("X 1 2").is_err());
        assert!(parse_path("M . .").is_err());
    }

    #[test]
    fn handles_smooth_cubic_and_arc_commands() {
        let segments = parse_path("M0 0 S 5 5 10 10").unwrap();
        assert!(matches!(
            segments[1],
            Segment::Cubic {
                x: 10.0,
                y: 10.0,
                ..
            }
        ));
        let arc = parse_path("M0 0 A 5 5 0 0 1 10 10").unwrap();
        assert!(matches!(arc.last(), Some(Segment::Cubic { .. })));
        if let Some(Segment::Cubic { x, y, .. }) = arc.last() {
            assert!((x - 10.0).abs() < 1e-9);
            assert!((y - 10.0).abs() < 1e-9);
        }
        assert_ne!(arc[1], Segment::Line { x: 10.0, y: 10.0 });
    }

    #[test]
    fn arcs_handle_degenerate_and_relative_commands_without_chording() {
        assert!(parse_path("M0 0 A5 5 0 2 1 4 4").is_err());
        let zero_radius = parse_path("M1 2 A0 5 0 0 1 9 7").unwrap();
        assert_eq!(zero_radius[1], Segment::Line { x: 9.0, y: 7.0 });
        let same_endpoint = parse_path("M3 4 A8 5 30 1 1 3 4").unwrap();
        assert_eq!(same_endpoint, vec![Segment::Move { x: 3.0, y: 4.0 }]);
        let relative = parse_path("M10 10 a8 5 35 1 0 12 4").unwrap();
        assert!(matches!(
            relative.last(),
            Some(Segment::Cubic {
                x: 22.0,
                y: 14.0,
                ..
            })
        ));
        assert!(relative.len() >= 2);
    }

    #[test]
    fn arc_flags_rotation_and_radii_correction_change_curve_not_endpoint() {
        let small = parse_path("M0 0 A20 20 45 0 1 30 20").unwrap();
        let large = parse_path("M0 0 A20 20 45 1 1 30 20").unwrap();
        let reverse = parse_path("M0 0 A20 20 45 0 0 30 20").unwrap();
        assert!(large.len() > small.len());
        assert_ne!(small, reverse);
        assert!(
            matches!(large.last(), Some(Segment::Cubic { x, y, .. }) if (*x - 30.0).abs() < 1e-9 && (*y - 20.0).abs() < 1e-9)
        );
    }

    #[test]
    fn quarter_circle_arc_approximation_stays_within_documented_error() {
        let segments = parse_path("M1 0 A1 1 0 0 1 0 1").unwrap();
        let Segment::Cubic {
            x1,
            y1,
            x2,
            y2,
            x,
            y,
        } = segments[1]
        else {
            panic!("quarter-circle arc should become one cubic");
        };
        let start = (1.0, 0.0);
        let control1 = (x1, y1);
        let control2 = (x2, y2);
        let end = (x, y);
        let mut max_radial_error: f64 = 0.0;
        for step in 0..=1000 {
            let t = step as f64 / 1000.0;
            let u = 1.0 - t;
            let px = u.powi(3) * start.0
                + 3.0 * u.powi(2) * t * control1.0
                + 3.0 * u * t.powi(2) * control2.0
                + t.powi(3) * end.0;
            let py = u.powi(3) * start.1
                + 3.0 * u.powi(2) * t * control1.1
                + 3.0 * u * t.powi(2) * control2.1
                + t.powi(3) * end.1;
            max_radial_error = max_radial_error.max((px.hypot(py) - 1.0).abs());
        }
        assert!(max_radial_error < 0.00028, "error: {max_radial_error}");
    }

    #[test]
    fn smooth_quadratic_without_a_previous_one_starts_from_the_current_point() {
        let segments = parse_path("M4 4 T 10 10").unwrap();
        assert!(matches!(segments[1], Segment::Cubic { .. }));
    }

    #[test]
    fn converts_quadratics_to_cubics() {
        let segments = parse_path("M0 0 Q 10 0 10 10").unwrap();
        assert!(matches!(segments[1], Segment::Cubic { .. }));
    }

    #[test]
    fn handles_compact_numbers() {
        let segments = parse_path("M.5.5L1e-2-2").unwrap();
        assert_eq!(segments[0], Segment::Move { x: 0.5, y: 0.5 });
        assert_eq!(segments[1], Segment::Line { x: 0.01, y: -2.0 });
    }

    #[test]
    fn collects_filled_paths_only() {
        let svg = r##"<svg width="10" height="10"><path d="M0 0 L1 1 Z" fill="#ff0000"/><path d="M2 2" fill="none"/><path d="M3 3" fill="rgb(0, 128, 255)" opacity="0"/></svg>"##;
        let paths = collect_paths(svg);
        assert_eq!(paths.len(), 1);
        assert_eq!(paths[0].fill, [255, 0, 0]);
    }

    #[test]
    fn reads_viewbox_dimensions() {
        assert_eq!(
            dimensions(r#"<svg viewBox="0 0 12 34" width="1" height="1">"#),
            (12.0, 34.0)
        );
        assert_eq!(
            dimensions(r#"<svg width="12px" height="34px">"#),
            (12.0, 34.0)
        );
    }

    #[test]
    fn drops_small_subpaths_and_rounds_coordinates() {
        let svg = r##"<svg><path d="M0 0 L10 0 L10 10 L0 10 ZM100 100 L101 100 L101 101 Z" fill="#ff0000"/></svg>"##;
        let cleaned = clean_paths(svg, 5.0, 0);
        assert!(cleaned.contains("M0 0"));
        assert!(!cleaned.contains("M100 100"));
        let rounded = clean_paths(
            r##"<svg><path d="M1.234 5.678 L9.876 5.432" fill="#ff0000"/></svg>"##,
            0.0,
            1,
        );
        assert!(rounded.contains("M1.2 5.7"));
    }

    #[test]
    fn reads_the_potrace_group_transform() {
        let svg = r##"<svg><g transform="translate(0,100) scale(0.1,-0.1)" fill="#000000"><path d="M1 2"/></g></svg>"##;
        assert_eq!(
            group_transform(svg),
            Some([0.1, 0.0, 0.0, -0.1, 0.0, 100.0])
        );
    }

    #[test]
    fn applies_an_affine_transform() {
        let shifted =
            transform_path_data("M10 10 L20 20", [0.1, 0.0, 0.0, -0.1, 0.0, 100.0]).unwrap();
        assert_eq!(shifted, "M1 99L2 98");
    }

    #[test]
    fn clean_paths_fast_paths_and_unparsable_input() {
        let svg = r##"<svg><path d="M1 2 L3 4" fill="#ff0000"/></svg>"##;
        assert_eq!(clean_paths(svg, 0.0, 0), svg);
        assert!(clean_paths(svg, 0.0, 2).contains("M1 2L3 4"));
        let garbage = r##"<svg><path d="nonsense" fill="#ff0000"/></svg>"##;
        assert_eq!(clean_paths(garbage, 5.0, 0), garbage);
        let curved = r##"<svg><path d="M0 0 C 1 1 2 2 3 3 Z" fill="#ff0000"/></svg>"##;
        assert!(clean_paths(curved, 0.0, 1).contains("C"));
    }

    #[test]
    fn limit_fills_ignores_paths_without_color() {
        let svg =
            r##"<svg><path d="M0 0"/><path d="M1 1" fill="#ff0000"/><path fill="#ff0000"/></svg>"##;
        assert!(limit_fills(svg, 1).contains("M0 0"));
    }

    #[test]
    fn replace_attribute_handles_missing_and_unterminated_attributes() {
        assert_eq!(replace_attribute("<path/>", "fill", "#fff"), "<path/>");
        assert_eq!(
            replace_attribute(r##"<path fill=""##, "fill", "#fff"),
            r##"<path fill=""##
        );
        assert_eq!(
            replace_attribute(r##"<path fill="#000"/>"##, "fill", "#fff"),
            r##"<path fill="#fff"/>"##
        );
    }

    #[test]
    fn limit_fills_keeps_documents_that_already_fit() {
        let svg = r##"<svg><path d="M0 0 L1 1" fill="#ff0000"/></svg>"##;
        assert_eq!(limit_fills(svg, 4), svg);
        assert_eq!(limit_fills(svg, 0), svg);
    }

    #[test]
    fn transforms_cubic_segments() {
        let out =
            transform_path_data("M0 0 C1 1 2 2 3 3 Z", [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]).unwrap();
        assert!(out.contains("C1 1 2 2 3 3"));
        assert!(out.ends_with('Z'));
    }

    #[test]
    fn attribute_rewrites_stay_well_formed() {
        let svg = r##"<svg><path d="M0 0 L10 0 L10 10 Z" fill="#ff0000"/><path d="M1 1 L5 1 L5 5 Z" fill="#ff0001"/><path d="M2 2 L9 2 L9 9 Z" fill="#00ff00"/></svg>"##;
        for output in [
            limit_fills(svg, 2),
            map_path_fills(svg, Some),
            clean_paths(svg, 1.0, 1),
            clean_paths(svg, 0.0, 2),
        ] {
            assert!(!output.contains("\"\""), "double quote in {output}");
        }
    }

    #[test]
    fn empty_paths_are_dropped() {
        let svg = r##"<svg><path d="" fill="#ff0000"/><path d="M0 0 L5 5" fill="#00ff00"/></svg>"##;
        let cleaned = clean_paths(svg, 0.0, 0);
        assert!(!cleaned.contains("d=\"\""));
        assert!(cleaned.contains("#00ff00"));
    }

    #[test]
    fn an_unterminated_attribute_is_left_alone() {
        let malformed = r##"<svg><path d="M0 0" fill="#ff0000/></svg>"##;
        assert_eq!(map_path_fills(malformed, Some), malformed);
    }

    #[test]
    fn map_path_fills_keeps_paths_without_fill() {
        let svg = r##"<svg><path d="M0 0"/><path d="M1 1" fill="#ff0000"/></svg>"##;
        assert_eq!(map_path_fills(svg, Some), svg);
    }

    #[test]
    fn malformed_colors_and_attributes_are_ignored() {
        assert_eq!(parse_color("#12345"), None);
        assert_eq!(parse_color("notacolor"), None);
        let _ = dimensions(r#"<svg width=12px height="3"></svg>"#);
    }

    #[test]
    fn caps_the_number_of_fills() {
        let svg = r##"<svg><path d="M0 0 L10 10" fill="#ff0000"/><path d="M0 0 L1 1" fill="#ff0101"/><path d="M0 0 L20 20" fill="#00ff00"/></svg>"##;
        let limited = limit_fills(svg, 2);
        let fills: std::collections::HashSet<&str> = limited
            .split("fill=\"")
            .skip(1)
            .map(|part| &part[..7])
            .collect();
        assert_eq!(fills.len(), 2);
        assert!(fills.contains("#00ff00"));
        assert_eq!(limited.matches("<path").count(), 3);
    }

    #[test]
    fn recolors_and_drops_path_fills() {
        let svg = r##"<svg><path d="M0 0" fill="#ff0000"/><path d="M1 1" fill="#00ff00"/></svg>"##;
        let merged = map_path_fills(svg, |color| {
            if color == [0, 255, 0] {
                Some([255, 0, 0])
            } else {
                Some(color)
            }
        });
        assert_eq!(merged.matches(r##"fill="#ff0000""##).count(), 2);
        let dropped = map_path_fills(svg, |color| {
            if color == [255, 0, 0] {
                None
            } else {
                Some(color)
            }
        });
        assert!(dropped.contains(r##"fill="#00ff00""##));
        assert!(!dropped.contains("#ff0000"));
        assert_eq!(dropped.matches("<path").count(), 1);
    }

    #[test]
    fn reads_path_data_regardless_of_fill() {
        let svg =
            r##"<svg><path d="M0 0 L1 1 Z" fill="none"/><path d="M2 2" fill="#ff0000"/></svg>"##;
        assert_eq!(
            path_data(svg),
            vec!["M0 0 L1 1 Z".to_string(), "M2 2".to_string()]
        );
    }

    #[test]
    fn offsets_path_data() {
        assert_eq!(
            offset_path_data("M0 0 C1 1 2 2 3 3 Z", 1.0, 2.0).unwrap(),
            "M1 2C2 3 3 4 4 5Z"
        );
        let shifted = offset_path_data("M1 2 L3 4", 10.0, -1.0).unwrap();
        assert_eq!(shifted, "M11 1L13 3");
    }

    #[test]
    fn post_process_simplifies_and_smooths_polylines() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg"><path d="M0 0 L5 0.1 L10 0 L10 10 L0 10 Z" fill="#111111"/></svg>"##;
        let simplified = post_process_paths(svg, 0.5, 0, 2);
        assert!(!simplified.contains("L5 0.1"));
        let smoothed = post_process_paths(svg, 0.0, 5, 2);
        assert!(smoothed.contains('C'));
        assert!(smoothed.contains(r##"fill="#111111""##));
    }

    #[test]
    fn smooth_rounds_open_and_short_runs_and_passes_cubics_through() {
        let open = post_process_paths(
            r##"<svg><path d="M0 0 L10 0 L10 10 L0 10" fill="#111111"/></svg>"##,
            0.0,
            5,
            2,
        );
        assert!(open.contains('C'));
        assert!(!open.contains('Z'));
        let short = post_process_paths(
            r##"<svg><path d="M0 0 L5 5" fill="#111111"/></svg>"##,
            0.0,
            5,
            2,
        );
        assert!(short.contains("M0 0"));
        let tiny_closed = post_process_paths(
            r##"<svg><path d="M0 0 L5 5 Z" fill="#111111"/></svg>"##,
            0.0,
            5,
            2,
        );
        assert!(tiny_closed.contains('Z'));
        let cubic = post_process_paths(
            r##"<svg><path d="M0 0 C1 1 2 2 3 3" fill="#111111"/></svg>"##,
            0.0,
            5,
            2,
        );
        assert!(cubic.contains('C'));
    }

    #[test]
    fn simplify_keeps_cubics_and_leading_lines() {
        let cubic = post_process_paths(
            r##"<svg><path d="M0 0 C1 1 2 2 3 3 L4 4" fill="#111111"/></svg>"##,
            0.5,
            0,
            2,
        );
        assert!(cubic.contains('C'));
        let leading = post_process_paths(
            r##"<svg><path d="L1 1 L2 2 L3 0" fill="#111111"/></svg>"##,
            0.5,
            0,
            2,
        );
        assert!(leading.contains('L'));
    }

    #[test]
    fn post_process_short_circuits_and_skips_unusable_paths() {
        let svg = r##"<svg><path d="M0 0 L5 5" fill="#111111"/></svg>"##;
        assert_eq!(post_process_paths(svg, 0.0, 0, 2), svg);
        let no_d = r##"<svg><path fill="#ff0000"/></svg>"##;
        assert_eq!(post_process_paths(no_d, 1.0, 1, 2), no_d);
        let bad = r##"<svg><path d="M" fill="#ff0000"/></svg>"##;
        assert_eq!(post_process_paths(bad, 1.0, 1, 2), bad);
    }

    #[test]
    fn rdp_handles_degenerate_endpoints() {
        let svg = r##"<svg><path d="M0 0 L5 5 L0 0" fill="#111111"/></svg>"##;
        assert!(post_process_paths(svg, 0.5, 0, 2).contains("M0 0"));
    }

    #[test]
    fn named_colors_and_open_tags_are_handled() {
        assert_eq!(parse_color("black"), Some([0, 0, 0]));
        assert_eq!(parse_color("white"), Some([255, 255, 255]));
        assert_eq!(parse_color("green"), Some([0, 128, 0]));
        assert_eq!(parse_color("blue"), Some([0, 0, 255]));
        let open = r##"<svg><path d="M0 0 L5 5" fill="#ff0000"></svg>"##;
        let _ = clean_paths(open, 0.0, 1);
        let _ = limit_fills(open, 1);
        let _ = map_path_fills(open, Some);
        let no_d = r##"<svg><path fill="#ff0000"/></svg>"##;
        assert_eq!(map_path_data(no_d, |_| Some("M0 0".into())), no_d);
        let bare = r##"<svg><path/></svg>"##;
        assert_eq!(map_path_data(bare, |_| Some("M0 0".into())), bare);
    }

    #[test]
    fn collect_paths_skips_unparsable_fills() {
        let svg =
            r##"<svg><path d="M0 0" fill="notacolor"/><path d="M1 1" fill="#00ff00"/></svg>"##;
        let paths = collect_paths(svg);
        assert_eq!(paths.len(), 1);
        assert_eq!(paths[0].fill, [0, 255, 0]);
    }

    #[test]
    fn tokenizer_reads_scientific_notation() {
        let segs = parse_path("M1e2 2E-1 L3.5e+1 0").unwrap();
        assert!(matches!(segs[1], Segment::Line { x, .. } if (x - 35.0).abs() < 1e-9));
    }

    #[test]
    fn arc_with_tiny_chord_uses_zero_factor() {
        let _ = parse_path("M0 0 A1 1 0 0 1 0.000000000001 0");
    }

    #[test]
    fn tokenizer_skips_bare_exponent_and_sign() {
        assert!(parse_path("M1e 2").is_err());
        assert!(parse_path("M+ 2").is_err());
    }

    #[test]
    fn format_number_trims_and_normalizes_zero() {
        assert_eq!(format_number(1.234), "1.234");
        assert_eq!(format_number(1.5), "1.5");
        assert_eq!(format_number(2.0), "2");
        assert_eq!(format_number(0.0001), "0");
        assert_eq!(format_number(-0.0001), "0");
    }

    #[test]
    fn path_data_reads_every_d_attribute() {
        let svg = r##"<svg><path d="M0 0"/><path d="M1 1"/></svg>"##;
        assert_eq!(path_data(svg), vec!["M0 0".to_string(), "M1 1".to_string()]);
    }

    #[test]
    fn attributes_skip_whitespace_before_value() {
        let svg = r##"<svg><path d = "M0 0" fill = "#ff0000"/></svg>"##;
        assert_eq!(collect_paths(svg).len(), 1);
    }

    #[test]
    fn collect_paths_skips_empty_and_transparent() {
        let svg = r##"<svg><path d="  " fill="#ff0000"/><path d="M1 1" fill="#ff0000" opacity="0"/></svg>"##;
        assert_eq!(collect_paths(svg).len(), 0);
    }

    #[test]
    fn dimensions_falls_back_when_viewbox_is_invalid() {
        assert_eq!(
            dimensions(r#"<svg viewBox="0 0 0 0" width="12" height="34"></svg>"#),
            (12.0, 34.0)
        );
    }

    #[test]
    fn parse_path_rejects_unsupported_command() {
        assert!(parse_path("M0 0 X1 1").is_err());
    }

    #[test]
    fn limit_fills_snaps_minor_colors_to_the_nearest_survivor() {
        // Three fills, limit 2: the lightest path snaps to the nearest kept color.
        let svg = r##"<svg><path d="M0 0 L100 100" fill="#ff0000"/><path d="M0 0 L1 1" fill="#ff0101"/><path d="M0 0 L50 50" fill="#00ff00"/></svg>"##;
        let limited = limit_fills(svg, 2);
        assert!(limited.contains(r##"fill="#ff0000""##));
        assert!(limited.contains(r##"fill="#00ff00""##));
        // The minor red snaps to the dominant red, not to green.
        assert!(!limited.contains(r##"fill="#ff0101""##));
        assert_eq!(limited.matches("<path").count(), 3);
    }

    #[test]
    fn limit_fills_ranks_by_path_data_length() {
        // The color with the most path data survives; the other snaps to it.
        let svg = r##"<svg><path d="M0 0 L10 10 L20 20 L30 30 L40 40" fill="#ff0000"/><path d="M0 0 L1 1" fill="#00ff00"/></svg>"##;
        let limited = limit_fills(svg, 1);
        assert!(limited.contains(r##"fill="#ff0000""##));
        assert!(!limited.contains(r##"fill="#00ff00""##));
    }

    #[test]
    fn map_path_data_rewrites_d_attributes() {
        let svg = r##"<svg><path d="M0 0 L1 1" fill="#ff0000"/><path d="M2 2"/></svg>"##;
        let mapped = map_path_data(svg, |data| {
            if data == "M0 0 L1 1" {
                Some("M9 9".into())
            } else {
                None
            }
        });
        assert!(mapped.contains(r##"d="M9 9""##));
        assert!(mapped.contains(r##"d="M2 2""##));
    }

    #[test]
    fn post_process_rounds_coordinates_to_the_requested_precision() {
        let svg =
            r##"<svg><path d="M0.4 0.6 L10.7 0.2 L10.1 10.9 L0.3 10.4 Z" fill="#111111"/></svg>"##;
        // Precision alone is a no-op: rounding only runs alongside simplify/smooth.
        assert_eq!(post_process_paths(svg, 0.0, 0, 2), svg);
        let rounded = post_process_paths(svg, 0.0001, 0, 2);
        assert!(rounded.contains("M0 1"));
        let precise = post_process_paths(svg, 0.0001, 0, 1);
        assert!(precise.contains("M0.4 0.6"));
    }

    #[test]
    fn post_process_smooths_closed_runs_with_cubics() {
        let svg = r##"<svg><path d="M0 0 L10 0 L10 10 L0 10 Z" fill="#111111"/></svg>"##;
        let smoothed = post_process_paths(svg, 0.0, 3, 2);
        assert!(smoothed.contains('C'));
        assert!(smoothed.contains('Z'));
        // Corner rounding pulls entry points inside the original corners.
        assert!(!smoothed.contains("M0 0"));
    }

    #[test]
    fn simplify_collinear_runs_to_endpoints() {
        // A straight run with a midpoint deviation below tolerance collapses.
        let svg = r##"<svg><path d="M0 0 L5 0.05 L10 0 L10 10 L0 10 Z" fill="#111111"/></svg>"##;
        let simplified = post_process_paths(svg, 0.5, 0, 2);
        assert!(!simplified.contains("L5 0.05"));
        assert!(simplified.contains("M0 0"));
    }

    #[test]
    fn path_data_and_collect_paths_agree_on_visible_paths() {
        let svg =
            r##"<svg><path d="M0 0 L1 1" fill="#ff0000"/><path d="M2 2" fill="none"/></svg>"##;
        assert_eq!(path_data(svg).len(), 2);
        assert_eq!(collect_paths(svg).len(), 1);
    }

    #[test]
    fn attributes_parse_quoted_and_unquoted_values() {
        let tag = r##"<path d="M0 0" fill='#ff0000' opacity=0.5/>"##;
        let attrs = attributes(tag);
        assert!(attrs.contains(&("d", "M0 0")));
        assert!(attrs.contains(&("fill", "#ff0000")));
        // Unquoted values are skipped by the parser (SVG requires quotes).
        assert!(!attrs.iter().any(|(key, _)| *key == "opacity"));
    }

    #[test]
    fn clean_paths_drops_subpaths_below_min_area_with_cubics() {
        // A cubic bulge sampled at 8 steps keeps its true area, so a large
        // curved subpath survives while a tiny one is dropped.
        let svg = r##"<svg><path d="M0 0 C0 10 10 10 10 0 Z M50 50 C50 51 51 51 51 50 Z" fill="#ff0000"/></svg>"##;
        let cleaned = clean_paths(svg, 5.0, 0);
        assert!(cleaned.contains("C0 10"));
        assert!(!cleaned.contains("C50 51"));
    }

    #[test]
    fn clean_paths_preserves_stroke_only_geometry() {
        let svg = r##"<svg><path d="M0 0 L100 0" fill="none" stroke="#000"/></svg>"##;
        // min_area 5.0 would drop the zero-area line; stroke-only paths keep it.
        assert!(clean_paths(svg, 5.0, 0).contains("M0 0L100 0"));
    }

    #[test]
    fn clean_paths_keeps_precision_processing_for_stroke_only_geometry() {
        let svg = r##"<svg><path d="M0.4 0 L100 0" fill="none" stroke="#000"/></svg>"##;
        assert!(clean_paths(svg, 5.0, 2).contains("d=\"M0 0L100 0\""));
    }

    #[test]
    fn cubic_area_flattening_adapts_to_high_curvature() {
        let mut points = Vec::new();
        flatten_cubic(
            (0.0, 0.0),
            (0.0, 1000.0),
            (1000.0, -1000.0),
            (1000.0, 0.0),
            0.01,
            0,
            &mut points,
        );
        assert!(points.len() > 8);
        assert_eq!(points.last(), Some(&(1000.0, 0.0)));
    }

    #[test]
    fn dimensions_falls_back_to_default_when_nothing_parses() {
        assert_eq!(dimensions("<svg></svg>"), (1000.0, 1000.0));
        assert_eq!(
            dimensions(r#"<svg width="0" height="0"></svg>"#),
            (1000.0, 1000.0)
        );
    }

    #[test]
    fn parse_color_handles_malformed_hex_and_rgb() {
        assert_eq!(parse_color("#1234567"), None);
        assert_eq!(parse_color("rgb()"), None);
        assert_eq!(parse_color("rgb(1,2,3,4,5)"), Some([1, 2, 3]));
        assert_eq!(parse_color("rgba(300, -20, 128)"), Some([255, 0, 128]));
    }

    #[test]
    fn map_path_fills_updates_and_removes_gradient_stops_and_rects() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg"><defs><linearGradient id="g"><stop offset="0%" stop-color="#ff0000"/><stop offset="100%" stop-color="#00ff00"/></linearGradient></defs><rect width="10" height="10" fill="url(#g)"/><rect width="5" height="5" fill="#0000ff"/><path d="M0 0h1Z" fill="#ff0000"/></svg>"##;
        let removed = map_path_fills(svg, |c| if c == [255, 0, 0] { None } else { Some(c) });
        assert!(!removed.contains("#ff0000"));
        assert!(removed.contains("stop-color=\"#00ff00\""));
        assert!(removed.contains("fill=\"url(#g)\""));
        assert!(removed.contains("fill=\"#0000ff\""));

        let merged = map_path_fills(svg, |c| {
            if c == [0, 0, 255] {
                Some([0, 255, 0])
            } else {
                Some(c)
            }
        });
        assert!(!merged.contains("#0000ff"));
        assert!(merged.contains("fill=\"#00ff00\""));
    }

    #[test]
    fn compact_adjacent_fills_shrinks_merged_mesh_gradients() {
        let mesh = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100" viewBox="0 0 100 100"><defs><linearGradient id="row-0" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#aa0000"/><stop offset="0.33" stop-color="#aa0000"/><stop offset="0.67" stop-color="#aa0000"/><stop offset="1" stop-color="#aa0000"/></linearGradient><linearGradient id="row-1" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#aa0000"/><stop offset="0.33" stop-color="#aa0000"/><stop offset="0.67" stop-color="#aa0000"/><stop offset="1" stop-color="#aa0000"/></linearGradient><linearGradient id="fade-1" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="0" y2="100"><stop offset="0" stop-color="#ffffff" stop-opacity="0"/><stop offset="1" stop-color="#ffffff" stop-opacity="1"/></linearGradient><mask id="mask-1"><rect width="100" height="100" fill="url(#fade-1)"/></mask></defs><rect width="100" height="100" fill="url(#row-0)"/><rect y="0" width="100" height="100" fill="url(#row-1)" mask="url(#mask-1)"/></svg>"##;
        let compacted = compact_adjacent_fills(mesh);
        assert!(compacted.len() < mesh.len() / 3);
        assert!(!compacted.contains("<defs>"));
        assert!(!compacted.contains("linearGradient"));
        assert!(!compacted.contains("mask-1"));
        assert!(compacted.contains(r##"fill="#aa0000""##));
        assert_eq!(compacted.matches("<rect").count(), 1);
    }

    #[test]
    fn compact_adjacent_fills_collapses_redundant_gradient_stops_and_preserves_fade_masks() {
        let mesh = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100"><defs><linearGradient id="row-0" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#112233"/><stop offset="0.25" stop-color="#112233"/><stop offset="0.5" stop-color="#112233"/><stop offset="0.75" stop-color="#112233"/><stop offset="1" stop-color="#445566"/></linearGradient><linearGradient id="fade-1"><stop offset="0" stop-color="#ffffff" stop-opacity="0"/><stop offset="1" stop-color="#ffffff" stop-opacity="1"/></linearGradient><mask id="mask-1"><rect width="100" height="100" fill="url(#fade-1)"/></mask></defs><rect width="100" height="100" fill="url(#row-0)"/><rect width="100" height="100" fill="#445566" mask="url(#mask-1)"/></svg>"##;
        // Deleting #ffffff should NOT touch fade-1's mask stops.
        let after_white_del =
            map_path_fills(mesh, |c| if c == [255, 255, 255] { None } else { Some(c) });
        assert!(after_white_del.contains("fade-1"));
        assert_eq!(after_white_del.matches("stop-opacity").count(), 2);

        let compacted = compact_adjacent_fills(&after_white_del);
        // 4 identical #112233 stops collapse to 2 (0 and 0.75) + 1 (#445566) = 3 stops in row-0 (+ 2 in fade-1).
        assert_eq!(compacted.matches("<stop").count(), 5);
        assert!(compacted.len() < mesh.len());
    }

    #[test]
    fn auto_simplify_colors_merges_closest_shades_and_shrinks_svg() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#aa0000"/><stop offset="0.2" stop-color="#ac0202"/><stop offset="0.4" stop-color="#ae0404"/><stop offset="0.6" stop-color="#0000aa"/><stop offset="0.8" stop-color="#0202ac"/><stop offset="1" stop-color="#0404ae"/></linearGradient></defs><rect width="100" height="100" fill="url(#g)"/></svg>"##;
        let (simplified, before, after) = auto_simplify_colors(svg);
        assert_eq!(before, 6);
        assert_eq!(after, 5);
        let (simplified2, _, after2) = auto_simplify_colors(&simplified);
        assert_eq!(after2, 4);
        assert!(simplified2.len() <= svg.len());
    }
}
