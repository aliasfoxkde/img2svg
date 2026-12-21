use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Tracer {
    #[default]
    Potrace,
    Vtracer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum PaletteMode {
    #[default]
    Balanced,
    Vivid,
}

fn d_quantize_k() -> u16 {
    8
}
fn d_resolution() -> u32 {
    900
}
fn d_smoothing() -> u8 {
    20
}
fn d_simplify() -> u8 {
    2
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
    #[serde(default = "d_simplify")]
    pub simplify: u8,
    #[serde(default)]
    pub cleanup: u8,
    #[serde(default)]
    pub palette_mode: PaletteMode,
    #[serde(default)]
    pub remove_background: bool,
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
    #[serde(default)]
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
    /// Pixels each traced layer grows into its neighbors to hide hairline
    /// seams; 0 keeps the crispest strokes.
    #[serde(default)]
    pub seam_overlap: u8,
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
            monochrome: false,
            tracer: Tracer::default(),
            connect_lines: 0,
            line_thickness: 0,
            min_area: 0,
            precision: 0,
            pre_contrast: 0,
            pre_brightness: 0,
            pre_threshold: 0,
            seam_overlap: 0,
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
            simplify: self.simplify.clamp(1, 12),
            cleanup: self.cleanup.clamp(0, 10),
            palette_mode: self.palette_mode,
            remove_background: self.remove_background,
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
        }
    }
}
