pub mod auto;
pub mod codecs;
pub mod edit;
pub mod error;
pub mod export;
pub mod gradient;
pub mod mask;
pub mod native;
pub mod preprocess;
pub mod raster;
pub mod settings;
pub mod svg;
pub mod trace;

pub use error::{Error, Result};
pub use export::{export, ExportFormat};
pub use native::decode;
pub use preprocess::{prepare, RgbaImage};
pub use settings::{GradientMode, PaletteMode, Quantizer, Settings};
pub use trace::{trace, vectorize, Traced};

/// Decode image bytes and trace them in one step (native hosts).
pub fn vectorize_bytes(bytes: &[u8], settings: &Settings) -> Result<Traced> {
    vectorize(decode(bytes)?, settings)
}
