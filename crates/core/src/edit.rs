use crate::svg::{attributes, fade_gradient_ranges, parse_color};

/// One editable color layer of a traced SVG.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LayerEdit {
    pub original: [u8; 3],
    pub color: [u8; 3],
    pub visible: bool,
}

/// Color adjustments applied to every edited layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Adjustments {
    pub brightness: i32,
    pub contrast: i32,
    pub saturation: i32,
    pub hue: i32,
}

impl Default for Adjustments {
    fn default() -> Self {
        Self {
            brightness: 100,
            contrast: 100,
            saturation: 100,
            hue: 0,
        }
    }
}

fn rgb_to_hsl(color: [u8; 3]) -> (f64, f64, f64) {
    let red = color[0] as f64 / 255.0;
    let green = color[1] as f64 / 255.0;
    let blue = color[2] as f64 / 255.0;
    let max = red.max(green).max(blue);
    let min = red.min(green).min(blue);
    let delta = max - min;
    let lightness = (max + min) / 2.0;
    let mut hue = 0.0;
    let mut saturation = 0.0;
    if delta > 0.0 {
        saturation = delta / (1.0 - (2.0 * lightness - 1.0).abs());
        hue = if max == red {
            ((green - blue) / delta) % 6.0
        } else if max == green {
            (blue - red) / delta + 2.0
        } else {
            (red - green) / delta + 4.0
        } * 60.0;
    }
    (((hue + 360.0) % 360.0) / 360.0, saturation, lightness)
}

fn hsl_to_rgb(hue: f64, saturation: f64, lightness: f64) -> [u8; 3] {
    let chroma = (1.0 - (2.0 * lightness - 1.0).abs()) * saturation;
    let section = hue * 6.0;
    let x = chroma * (1.0 - (section % 2.0 - 1.0).abs());
    let (red, green, blue) = match section {
        s if s < 1.0 => (chroma, x, 0.0),
        s if s < 2.0 => (x, chroma, 0.0),
        s if s < 3.0 => (0.0, chroma, x),
        s if s < 4.0 => (0.0, x, chroma),
        s if s < 5.0 => (x, 0.0, chroma),
        _ => (chroma, 0.0, x),
    };
    let match_value = lightness - chroma / 2.0;
    [
        ((red + match_value) * 255.0).round() as u8,
        ((green + match_value) * 255.0).round() as u8,
        ((blue + match_value) * 255.0).round() as u8,
    ]
}

impl Adjustments {
    /// Same math as the browser editor: brightness, then contrast, then
    /// HSL saturation and hue.
    pub fn apply(&self, color: [u8; 3]) -> [u8; 3] {
        let brightness = self.brightness.clamp(0, 200) as f64 / 100.0;
        let contrast = self.contrast.clamp(0, 200) as f64 - 100.0;
        let factor = (259.0 * (contrast + 255.0)) / (255.0 * (259.0 - contrast));
        let adjusted = color
            .map(|value| ((value as f64 * brightness - 128.0) * factor + 128.0).clamp(0.0, 255.0));
        let (mut hue, mut saturation, lightness) = rgb_to_hsl([
            adjusted[0].round() as u8,
            adjusted[1].round() as u8,
            adjusted[2].round() as u8,
        ]);
        hue = ((hue + self.hue as f64 / 360.0) % 1.0 + 1.0) % 1.0;
        saturation = (saturation * self.saturation.clamp(0, 200) as f64 / 100.0).clamp(0.0, 1.0);
        hsl_to_rgb(hue, saturation, lightness)
    }
}

/// Distinct fills and gradient stop colors in document order.
pub fn unique_fills(svg: &str) -> Vec<[u8; 3]> {
    let fade_ranges = fade_gradient_ranges(svg);
    let mut fills = Vec::new();
    let mut rest = svg;
    let mut cursor = 0usize;
    while let Some(offset) = next_color_tag(rest) {
        cursor += offset;
        rest = &rest[offset..];
        let end = rest.find('>').map(|at| at + 1).unwrap_or(rest.len());
        let tag = &rest[..end];
        let is_stop = tag.starts_with("<stop");
        if is_stop && fade_ranges.iter().any(|&(s, e)| cursor >= s && cursor < e) {
            cursor += end;
            rest = &rest[end..];
            continue;
        }
        let attr = if is_stop { "stop-color" } else { "fill" };
        if let Some(color) = attributes(tag)
            .iter()
            .find(|(key, _)| *key == attr)
            .and_then(|(_, value)| parse_color(value))
        {
            if !fills.contains(&color) {
                fills.push(color);
            }
        }
        cursor += end;
        rest = &rest[end..];
    }
    fills
}

fn next_color_tag(input: &str) -> Option<usize> {
    ["<path", "<stop", "<rect"]
        .into_iter()
        .filter_map(|needle| input.find(needle))
        .min()
}

fn replace_named_color(tag: &str, name: &str, color: [u8; 3]) -> String {
    let hex = format!("#{:02x}{:02x}{:02x}", color[0], color[1], color[2]);
    let needle = format!("{name}=\"");
    if let Some(index) = tag.find(&needle) {
        let start = index + needle.len();
        let end = tag[start..]
            .find('"')
            .map(|offset| start + offset)
            .unwrap_or(tag.len());
        format!("{}{}{}", &tag[..start], hex, &tag[end..])
    } else {
        insert_attribute(tag, &format!("{name}=\"{hex}\""))
    }
}

fn insert_attribute(tag: &str, attribute: &str) -> String {
    let mut out = tag.to_string();
    let insert = if let Some(at) = out.rfind("/>") {
        at
    } else {
        out.rfind('>').unwrap_or(out.len())
    };
    out.insert_str(insert, &format!(" {attribute}"));
    out
}

/// Rewrite a traced SVG (including `<path>` fills, `<stop>` gradient colors,
/// and solid `<rect>` backgrounds) with layer colors, visibility and adjustments.
pub fn apply_edits(svg: &str, layers: &[LayerEdit], adjustments: &Adjustments) -> String {
    let fade_ranges = fade_gradient_ranges(svg);
    let mut out = String::with_capacity(svg.len());
    let mut rest = svg;
    let mut cursor = 0usize;
    while let Some(start) = next_color_tag(rest) {
        out.push_str(&rest[..start]);
        cursor += start;
        rest = &rest[start..];
        let end = rest.find('>').map(|at| at + 1).unwrap_or(rest.len());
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
        // Leave gradient references (fill="url(#...)") untouched.
        if !is_stop && raw_value.is_some_and(|v| v.trim_start().starts_with("url(")) {
            out.push_str(tag);
            cursor += end;
            rest = &rest[end..];
            continue;
        }
        let original = raw_value.and_then(parse_color).unwrap_or([0, 0, 0]);
        let edited = layers.iter().find(|layer| layer.original == original);
        match edited {
            Some(layer) if !layer.visible && is_stop => {
                out.push_str(&insert_attribute(tag, "stop-opacity=\"0\""))
            }
            Some(layer) if !layer.visible => {
                out.push_str(&insert_attribute(tag, "display=\"none\""))
            }
            Some(layer) => out.push_str(&replace_named_color(
                tag,
                attr,
                adjustments.apply(layer.color),
            )),
            None => out.push_str(tag),
        }
        cursor += end;
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><path d="M0 0 L1 1 Z" fill="#ff0000"/><path d="M2 2 L3 3 Z" fill="#00ff00"/><path d="M4 4 L5 5 Z" fill="#ff0000"/></svg>"##;

    #[test]
    fn finds_distinct_fills_in_order() {
        assert_eq!(unique_fills(SVG), vec![[255, 0, 0], [0, 255, 0]]);
    }

    #[test]
    fn hue_rotation_keeps_unlisted_layers() {
        let layers = vec![LayerEdit {
            original: [255, 0, 0],
            color: [255, 0, 0],
            visible: true,
        }];
        let adjustments = Adjustments {
            hue: 200,
            ..Adjustments::default()
        };
        let edited = apply_edits(SVG, &layers, &adjustments);
        assert!(edited.contains("#00ff00"));
        assert!(!edited.contains("#ff0000"));
    }

    #[test]
    fn hue_rotation_covers_every_sector() {
        for hue in [0, 60, 120, 180, 240, 300, 350] {
            let layers = vec![LayerEdit {
                original: [255, 0, 0],
                color: [255, 0, 0],
                visible: true,
            }];
            let adjustments = Adjustments {
                hue,
                ..Adjustments::default()
            };
            assert!(apply_edits(SVG, &layers, &adjustments).contains("<path"));
        }
    }

    #[test]
    fn a_path_without_fill_gets_one() {
        let svg = r##"<svg><path d="M0 0 L1 1"/></svg>"##;
        let layers = vec![LayerEdit {
            original: [0, 0, 0],
            color: [10, 20, 30],
            visible: true,
        }];
        let edited = apply_edits(svg, &layers, &Adjustments::default());
        assert!(edited.contains("fill=\"#0a141e\""));
    }

    #[test]
    fn hidden_layers_are_marked_not_painted() {
        let layers = vec![LayerEdit {
            original: [255, 0, 0],
            color: [255, 0, 0],
            visible: false,
        }];
        let edited = apply_edits(SVG, &layers, &Adjustments::default());
        assert!(edited.contains("display=\"none\""));
        assert!(!edited.contains("/ display=\"none\">"));
        assert!(edited.contains("display=\"none\"/>"));
    }

    #[test]
    fn inserts_fill_before_self_closing_slash() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg"><path d="M0 0 L1 1 Z"/></svg>"##;
        let layers = vec![LayerEdit {
            original: [0, 0, 0],
            color: [10, 20, 30],
            visible: true,
        }];
        let edited = apply_edits(svg, &layers, &Adjustments::default());
        assert!(edited.contains("fill=\"#0a141e\"/>"));
        assert!(!edited.contains("/ fill="));
    }

    #[test]
    fn edits_and_adjusts_gradient_stops_and_solid_rects() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg"><defs><linearGradient id="g"><stop offset="0" stop-color="#ff0000"/><stop offset="1" stop-color="#0000ff"/></linearGradient></defs><rect width="10" height="10" fill="url(#g)"/></svg>"##;
        assert_eq!(unique_fills(svg), vec![[255, 0, 0], [0, 0, 255]]);
        let layers = vec![
            LayerEdit {
                original: [255, 0, 0],
                color: [0, 255, 0],
                visible: true,
            },
            LayerEdit {
                original: [0, 0, 255],
                color: [0, 0, 255],
                visible: false,
            },
        ];
        let edited = apply_edits(svg, &layers, &Adjustments::default());
        assert!(edited.contains(r##"stop-color="#00ff00""##));
        assert!(edited.contains(r#"stop-opacity="0""#));
        assert!(edited.contains(r#"fill="url(#g)""#));
    }

    #[test]
    fn neutral_adjustments_keep_colors() {
        let adjustments = Adjustments::default();
        assert_eq!(adjustments.apply([12, 200, 77]), [12, 200, 77]);
    }

    #[test]
    fn zero_saturation_is_gray() {
        let adjustments = Adjustments {
            saturation: 0,
            ..Adjustments::default()
        };
        let color = adjustments.apply([255, 0, 0]);
        assert_eq!(color[0], color[1]);
        assert_eq!(color[1], color[2]);
    }

    #[test]
    fn recolors_and_hides_layers() {
        let layers = vec![
            LayerEdit {
                original: [255, 0, 0],
                color: [0, 0, 255],
                visible: true,
            },
            LayerEdit {
                original: [0, 255, 0],
                color: [0, 255, 0],
                visible: false,
            },
        ];
        let edited = apply_edits(SVG, &layers, &Adjustments::default());
        assert_eq!(edited.matches("fill=\"#0000ff\"").count(), 2);
        assert_eq!(edited.matches("display=\"none\"").count(), 1);
    }

    #[test]
    fn hidden_gradient_stops_get_zero_opacity() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg"><defs><linearGradient id="g"><stop offset="0" stop-color="#ff0000"/><stop offset="1" stop-color="#00ff00"/></linearGradient></defs><rect width="10" height="10" fill="url(#g)"/></svg>"##;
        let layers = vec![LayerEdit {
            original: [255, 0, 0],
            color: [255, 0, 0],
            visible: false,
        }];
        let edited = apply_edits(svg, &layers, &Adjustments::default());
        assert!(edited.contains("stop-opacity=\"0\""));
    }

    #[test]
    fn gray_colors_ignore_hue_rotation() {
        let adjustments = Adjustments {
            hue: 90,
            ..Adjustments::default()
        };
        assert_eq!(adjustments.apply([128, 128, 128]), [128, 128, 128]);
    }
}
