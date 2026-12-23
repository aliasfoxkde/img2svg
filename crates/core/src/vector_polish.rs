use crate::svg::{self, Segment};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolishProfile {
    Off,
    Conservative,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PolishOptions {
    pub profile: PolishProfile,
}

impl Default for PolishOptions {
    fn default() -> Self {
        Self {
            profile: PolishProfile::Off,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PolishReport {
    pub paths_seen: usize,
    pub paths_skipped: usize,
    pub segments_before: usize,
    pub segments_after: usize,
    pub geometry_changed: bool,
    pub max_deviation: f64,
}

/// Apply only exact, topology-preserving path reductions. This initial safe
/// pass removes duplicate forward-collinear line anchors and cubic segments
/// that describe a monotone straight line exactly. Fitting noisy curves is
/// deliberately deferred until the validation corpus and measurements exist.
pub fn polish_svg(svg_text: &str, options: PolishOptions) -> (String, PolishReport) {
    let mut report = PolishReport {
        paths_seen: 0,
        paths_skipped: 0,
        segments_before: 0,
        segments_after: 0,
        geometry_changed: false,
        max_deviation: 0.0,
    };
    if options.profile == PolishProfile::Off {
        return (svg_text.to_string(), report);
    }
    let output = svg::map_path_data(svg_text, |data| {
        report.paths_seen += 1;
        match svg::parse_path(data) {
            Ok(segments) => {
                report.segments_before += segments.len();
                let polished = simplify_exact(&segments);
                report.segments_after += polished.len();
                if polished != segments {
                    report.geometry_changed = true;
                    Some(serialize(&polished))
                } else {
                    None
                }
            }
            Err(_) => {
                report.paths_skipped += 1;
                None
            }
        }
    });
    (output, report)
}

fn simplify_exact(segments: &[Segment]) -> Vec<Segment> {
    let mut result: Vec<Segment> = Vec::with_capacity(segments.len());
    let mut current = (0.0, 0.0);
    let mut subpath_start = current;
    for segment in segments {
        match *segment {
            Segment::Move { x, y } => {
                result.push(*segment);
                current = (x, y);
                subpath_start = current;
            }
            Segment::Line { x, y } => {
                append_line(&mut result, current, (x, y));
                current = (x, y);
            }
            Segment::Cubic {
                x1,
                y1,
                x2,
                y2,
                x,
                y,
            } => {
                if exact_monotone_line(current, (x1, y1), (x2, y2), (x, y)) {
                    append_line(&mut result, current, (x, y));
                } else {
                    result.push(*segment);
                }
                current = (x, y);
            }
            Segment::Close => {
                result.push(Segment::Close);
                current = subpath_start;
            }
        }
    }
    result
}

fn append_line(result: &mut Vec<Segment>, start: (f64, f64), end: (f64, f64)) {
    if same_point(start, end) {
        return;
    }
    if let Some(Segment::Line { x, y }) = result.last().copied() {
        let previous_start = endpoint_before(result, result.len() - 1);
        if forward_collinear(previous_start, (x, y), end) {
            result.pop();
        }
    }
    result.push(Segment::Line { x: end.0, y: end.1 });
}

fn endpoint_before(segments: &[Segment], end: usize) -> (f64, f64) {
    for segment in segments[..end].iter().rev() {
        match *segment {
            Segment::Move { x, y } | Segment::Line { x, y } | Segment::Cubic { x, y, .. } => {
                return (x, y)
            }
            Segment::Close => continue,
        }
    }
    (0.0, 0.0)
}

fn same_point(a: (f64, f64), b: (f64, f64)) -> bool {
    a.0 == b.0 && a.1 == b.1
}

fn forward_collinear(a: (f64, f64), b: (f64, f64), c: (f64, f64)) -> bool {
    let ab = (b.0 - a.0, b.1 - a.1);
    let bc = (c.0 - b.0, c.1 - b.1);
    let cross = ab.0 * bc.1 - ab.1 * bc.0;
    cross == 0.0 && ab.0 * bc.0 + ab.1 * bc.1 >= 0.0
}

fn exact_monotone_line(start: (f64, f64), c1: (f64, f64), c2: (f64, f64), end: (f64, f64)) -> bool {
    let dx = end.0 - start.0;
    let dy = end.1 - start.1;
    if dx == 0.0 && dy == 0.0 {
        return same_point(start, c1) && same_point(start, c2);
    }
    let cross = |p: (f64, f64)| dx * (p.1 - start.1) - dy * (p.0 - start.0);
    if cross(c1) != 0.0 || cross(c2) != 0.0 {
        return false;
    }
    let denominator = dx * dx + dy * dy;
    let t1 = ((c1.0 - start.0) * dx + (c1.1 - start.1) * dy) / denominator;
    let t2 = ((c2.0 - start.0) * dx + (c2.1 - start.1) * dy) / denominator;
    0.0 <= t1 && t1 <= t2 && t2 <= 1.0
}

fn serialize(segments: &[Segment]) -> String {
    let mut output = String::new();
    for segment in segments {
        match *segment {
            Segment::Move { x, y } => output.push_str(&format!(
                "M{} {}",
                svg::format_number(x),
                svg::format_number(y)
            )),
            Segment::Line { x, y } => output.push_str(&format!(
                "L{} {}",
                svg::format_number(x),
                svg::format_number(y)
            )),
            Segment::Cubic {
                x1,
                y1,
                x2,
                y2,
                x,
                y,
            } => output.push_str(&format!(
                "C{} {} {} {} {} {}",
                svg::format_number(x1),
                svg::format_number(y1),
                svg::format_number(x2),
                svg::format_number(y2),
                svg::format_number(x),
                svg::format_number(y)
            )),
            Segment::Close => output.push('Z'),
        }
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_is_a_byte_for_byte_noop() {
        let source = "<svg><path d=\"M0 0L1 0L2 0Z\"/></svg>";
        let (result, report) = polish_svg(source, PolishOptions::default());
        assert_eq!(result, source);
        assert!(!report.geometry_changed);
    }

    #[test]
    fn conservative_profile_collapses_exact_redundant_lines_and_cubics() {
        let source = "<svg><path d=\"M0 0L1 0L2 0C3 0 4 0 5 0Z\" fill=\"#000\"/></svg>";
        let (result, report) = polish_svg(
            source,
            PolishOptions {
                profile: PolishProfile::Conservative,
            },
        );
        assert_eq!(result, "<svg><path d=\"M0 0L5 0Z\" fill=\"#000\"/></svg>");
        assert_eq!(report.segments_before, 5);
        assert_eq!(report.segments_after, 3);
        assert_eq!(report.max_deviation, 0.0);
    }

    #[test]
    fn malformed_paths_are_preserved_and_counted_as_skipped() {
        let source = "<svg><path d=\"M0\"/></svg>";
        let (result, report) = polish_svg(
            source,
            PolishOptions {
                profile: PolishProfile::Conservative,
            },
        );
        assert_eq!(result, source);
        assert_eq!(report.paths_skipped, 1);
    }

    #[test]
    fn unchanged_curve_path_is_reported_without_rewriting() {
        let source = "<svg><path d=\"M0 0C0 5 5 5 5 0\"/></svg>";
        let (result, report) = polish_svg(
            source,
            PolishOptions {
                profile: PolishProfile::Conservative,
            },
        );
        assert_eq!(result, source);
        assert_eq!(report.paths_seen, 1);
        assert_eq!(report.segments_before, report.segments_after);
        assert!(!report.geometry_changed);
    }

    #[test]
    fn a_curved_cubic_is_preserved_when_redundant_lines_are_removed() {
        let segments = [
            Segment::Move { x: 0.0, y: 0.0 },
            Segment::Line { x: 1.0, y: 0.0 },
            Segment::Line { x: 2.0, y: 0.0 },
            Segment::Cubic {
                x1: 2.0,
                y1: 5.0,
                x2: 5.0,
                y2: 5.0,
                x: 5.0,
                y: 0.0,
            },
            Segment::Close,
        ];
        let polished = simplify_exact(&segments);
        assert_eq!(
            polished,
            vec![
                Segment::Move { x: 0.0, y: 0.0 },
                Segment::Line { x: 2.0, y: 0.0 },
                segments[3],
                Segment::Close,
            ]
        );
        assert!(serialize(&polished).contains("C2 5 5 5 5 0"));
    }

    #[test]
    fn degenerate_cubic_and_point_cases_keep_only_exact_geometry() {
        let origin = (0.0, 0.0);
        assert!(exact_monotone_line(origin, origin, origin, origin));
        assert!(!exact_monotone_line(origin, (0.0, 1.0), origin, origin));
        assert!(!exact_monotone_line(
            origin,
            (2.0, 0.0),
            (1.0, 0.0),
            (3.0, 0.0)
        ));
        assert!(!exact_monotone_line(
            origin,
            (1.0, 1.0),
            (2.0, 2.0),
            (3.0, 0.0)
        ));

        let mut output = Vec::new();
        append_line(&mut output, origin, origin);
        assert!(output.is_empty());
        assert_eq!(endpoint_before(&[Segment::Close], 1), origin);
    }

    #[test]
    fn append_line_replaces_a_forward_collinear_line() {
        let mut output = vec![
            Segment::Move { x: 0.0, y: 0.0 },
            Segment::Line { x: 1.0, y: 0.0 },
        ];
        append_line(&mut output, (1.0, 0.0), (2.0, 0.0));
        assert_eq!(
            output,
            vec![
                Segment::Move { x: 0.0, y: 0.0 },
                Segment::Line { x: 2.0, y: 0.0 },
            ]
        );
    }
}
