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
        }
    }
}
