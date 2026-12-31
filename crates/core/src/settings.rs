use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Tracer {
    #[default]
    Potrace,
    Vtracer,
    #[serde(
        rename = "layered_color",
        alias = "layered-color",
        alias = "layeredcolor"
    )]
    LayeredColor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum PaletteMode {
    #[default]
    Balanced,
    Vivid,
    Minimal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Quantizer {
    #[default]
    Histogram,
    Kmeans,
    Oklab,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum GradientMode {
    #[default]
    Auto,
    Off,
    Linear,
    Radial,
    Mesh,
    /// Stylized 2–3 stop smooth gradient averaged along the dominant axis.
    Averaged,
}

fn d_quantize_k() -> u16 {
    8
}
fn d_resolution() -> u32 {
    700
}
fn d_smoothing() -> u8 {
    20
}
fn d_simplify() -> u8 {
    10
}
fn d_min_area() -> u32 {
    5
}
fn d_alphamax() -> f64 {
    1.0
}
fn d_turnpolicy() -> u8 {
    4
}
fn d_gradient_angle() -> i16 {
    -1
}
fn d_gradient_softness() -> u8 {
    55
}

/// Tracing controls shared by the browser app and the local API.
/// Field names match the sample manifest and the original HTTP API.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default = "d_quantize_k")]
    pub quantize_k: u16,
    #[serde(default = "d_resolution")]
    pub resolution: u32,
    #[serde(default = "d_smoothing")]
    pub smoothing: u8,
    /// Speck filtering threshold (1 retains fine detail, 10 is the default, 20 is aggressive).
    #[serde(default = "d_simplify")]
    pub simplify: u8,
    #[serde(default)]
    pub cleanup: u8,
    #[serde(default)]
    pub palette_mode: PaletteMode,
    #[serde(default)]
    pub remove_background: bool,
    /// Remove high-confidence, baked-in gray checkerboard cells before edge background removal.
    #[serde(default)]
    pub recover_checkerboard: bool,
    #[serde(default)]
    pub monochrome: bool,
    #[serde(default)]
    pub tracer: Tracer,
    /// Close gaps up to this many pixels before tracing.
    #[serde(default)]
    pub connect_lines: u8,
    /// Grow (+) or shrink (-) every traced layer, in pixels.
    #[serde(default)]
    pub line_thickness: i8,
    /// Drop traced subpaths smaller than this many square pixels.
    #[serde(default = "d_min_area")]
    pub min_area: u32,
    /// Coordinate rounding: 0 keeps the default, 1 rounds to 0.1 px, 2 to 1 px.
    #[serde(default)]
    pub precision: u8,
    /// Input contrast applied before tracing, -100 to 100.
    #[serde(default)]
    pub pre_contrast: i32,
    /// Input brightness applied before tracing, -100 to 100.
    #[serde(default)]
    pub pre_brightness: i32,
    /// Binarize the input at this luminance before tracing; 0 disables it.
    #[serde(default)]
    pub pre_threshold: u32,
    /// Grow neighboring Potrace masks into each other inside the silhouette (0–2 px).
    /// Default 0 keeps thin strokes sharp like the original NPM converter.
    #[serde(default)]
    pub seam_overlap: u8,
    /// Potrace corner sharpness threshold (0.0 sharp – 1.334 smooth).
    #[serde(default = "d_alphamax")]
    pub alphamax: f64,
    /// Potrace turn policy (0 black, 1 white, 2 left, 3 right, 4 minority, 5 majority, 6 random).
    #[serde(default = "d_turnpolicy")]
    pub turnpolicy: u8,
    /// Color quantization algorithm (`histogram` matches the original NPM converter; `oklab` is experimental).
    #[serde(default)]
    pub quantizer: Quantizer,
    /// Invert input luminance before tracing (useful for white-on-black artwork).
    #[serde(default)]
    pub invert: bool,
    /// SVG gradient detection mode (`auto`, `off`, `linear`, `radial`, `mesh`).
    #[serde(default)]
    pub gradient_mode: GradientMode,
    /// Explicit gradient stop / mesh density count; 0 follows `quantize_k`.
    #[serde(default)]
    pub gradient_stops: u16,
    /// Fixed linear gradient angle in degrees (0–359); -1 auto-detects.
    #[serde(default = "d_gradient_angle")]
    pub gradient_angle: i16,
    /// Blend softness / radius spread for 2D radial meshes (10–100%).
    #[serde(default = "d_gradient_softness")]
    pub gradient_softness: u8,
    /// Edge-complexity tolerance for keeping whole-image gradients (0 strict – 100 aggressive).
    #[serde(default)]
    pub gradient_complexity: u8,
    /// Fit per-shape `<linearGradient>` fills inside traced paths on complex images.
    #[serde(default)]
    pub region_gradients: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            quantize_k: d_quantize_k(),
            resolution: d_resolution(),
            smoothing: d_smoothing(),
            simplify: d_simplify(),
            cleanup: 0,
            palette_mode: PaletteMode::Balanced,
            remove_background: false,
            recover_checkerboard: false,
            monochrome: false,
            tracer: Tracer::default(),
            connect_lines: 0,
            line_thickness: 0,
            min_area: 5,
            precision: 0,
            pre_contrast: 0,
            pre_brightness: 0,
            pre_threshold: 0,
            seam_overlap: 0,
            alphamax: d_alphamax(),
            turnpolicy: d_turnpolicy(),
            quantizer: Quantizer::default(),
            invert: false,
            gradient_mode: GradientMode::default(),
            gradient_stops: 0,
            gradient_angle: d_gradient_angle(),
            gradient_softness: d_gradient_softness(),
            gradient_complexity: 0,
            region_gradients: false,
        }
    }
}

impl Settings {
    /// Clamp every knob to the range the original API accepted.
    pub fn clamped(&self) -> Self {
        Self {
            quantize_k: self.quantize_k.clamp(2, 256),
            resolution: self.resolution.clamp(400, 1500),
            smoothing: self.smoothing.clamp(1, 100),
            simplify: self.simplify.clamp(1, 20),
            cleanup: self.cleanup.clamp(0, 10),
            palette_mode: self.palette_mode,
            remove_background: self.remove_background,
            recover_checkerboard: self.recover_checkerboard,
            monochrome: self.monochrome,
            tracer: self.tracer,
            connect_lines: self.connect_lines.clamp(0, 4),
            line_thickness: self.line_thickness.clamp(-3, 3),
            min_area: self.min_area.clamp(0, 50),
            precision: self.precision.min(2),
            pre_contrast: self.pre_contrast.clamp(-100, 100),
            pre_brightness: self.pre_brightness.clamp(-100, 100),
            pre_threshold: self.pre_threshold.min(254),
            seam_overlap: self.seam_overlap.min(2),
            alphamax: if self.alphamax.is_finite() {
                self.alphamax.clamp(0.0, 1.334)
            } else {
                d_alphamax()
            },
            turnpolicy: self.turnpolicy.min(6),
            quantizer: self.quantizer,
            invert: self.invert,
            gradient_mode: self.gradient_mode,
            gradient_stops: if self.gradient_stops == 0 {
                0
            } else {
                self.gradient_stops.clamp(2, 32)
            },
            gradient_angle: if self.gradient_angle < 0 {
                -1
            } else {
                self.gradient_angle % 360
            },
            gradient_softness: self.gradient_softness.clamp(10, 100),
            gradient_complexity: self.gradient_complexity.min(100),
            region_gradients: self.region_gradients,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_sharp_classic_potrace_behavior() {
        let settings = Settings::default();
        assert_eq!(settings.seam_overlap, 0);
        assert_eq!(settings.alphamax, 1.0);
        assert_eq!(settings.turnpolicy, 4);
        assert_eq!(settings.quantizer, Quantizer::Histogram);
        assert_eq!(settings.simplify, 10);
        assert_eq!(settings.min_area, 5);
        assert!(!settings.invert);
        assert!(!settings.recover_checkerboard);
    }

    #[test]
    fn new_experimental_settings_round_trip_through_shared_json_schema() {
        let parsed: Settings = serde_json::from_str(
            r#"{"recover_checkerboard":true,"quantizer":"oklab","palette_mode":"minimal"}"#,
        )
        .unwrap();
        assert!(parsed.recover_checkerboard);
        assert_eq!(parsed.quantizer, Quantizer::Oklab);
        assert_eq!(parsed.palette_mode, PaletteMode::Minimal);
        assert!(parsed.clamped().recover_checkerboard);
    }

    #[test]
    fn clamped_bounds_new_fields_and_sanitizes_nan() {
        let settings = Settings {
            seam_overlap: 9,
            alphamax: f64::NAN,
            turnpolicy: 99,
            ..Settings::default()
        }
        .clamped();
        assert_eq!(settings.seam_overlap, 2);
        assert_eq!(settings.alphamax, 1.0);
        assert_eq!(settings.turnpolicy, 6);

        let high = Settings {
            alphamax: 5.0,
            ..Settings::default()
        }
        .clamped();
        assert_eq!(high.alphamax, 1.334);
    }

    #[test]
    fn resolution_defaults_and_clamps_to_1500_pixels() {
        assert_eq!(Settings::default().resolution, 700);
        let high = Settings {
            resolution: 2000,
            ..Settings::default()
        }
        .clamped();
        assert_eq!(high.resolution, 1500);
        let kept = Settings {
            resolution: 1500,
            ..Settings::default()
        }
        .clamped();
        assert_eq!(kept.resolution, 1500);
    }

    #[test]
    fn deserializes_legacy_json_without_new_fields() {
        let parsed: Settings = serde_json::from_str(r#"{"quantize_k":6,"smoothing":12}"#).unwrap();
        assert_eq!(parsed.quantize_k, 6);
        assert_eq!(parsed.seam_overlap, 0);
        assert_eq!(parsed.alphamax, 1.0);
        assert_eq!(parsed.simplify, 10);
        assert_eq!(parsed.min_area, 5);
        assert_eq!(parsed.turnpolicy, 4);
        assert_eq!(parsed.quantizer, Quantizer::Histogram);
        assert!(!parsed.invert);
    }

    #[test]
    fn gradient_angle_wraps_into_range() {
        let settings = Settings {
            gradient_angle: 400,
            ..Settings::default()
        }
        .clamped();
        assert_eq!(settings.gradient_angle, 40);
    }
}
