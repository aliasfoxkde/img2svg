pub mod auto;
pub mod codecs;
pub mod edit;
pub mod error;
pub mod export;
pub mod gradient;
pub mod layered;
pub mod mask;
pub mod native;
pub mod preprocess;
pub mod quality;
pub mod raster;
pub mod settings;
pub mod svg;
pub mod trace;
pub mod vector_polish;

pub use error::{Error, Result};
pub use export::{export, ExportFormat};
pub use native::decode;
pub use preprocess::{prepare, RgbaImage};
pub use settings::{GradientMode, PaletteMode, Quantizer, Settings, Tracer};
pub use trace::{trace, vectorize, Traced};

/// Decode image bytes and trace them in one step (native hosts).
pub fn vectorize_bytes(bytes: &[u8], settings: &Settings) -> Result<Traced> {
    vectorize(decode(bytes)?, settings)
}

#[cfg(test)]
mod tests {
    use crate::settings::Settings;

    #[test]
    fn vectorize_bytes_decodes_and_traces() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8" viewBox="0 0 8 8"><path d="M0 0 L8 0 L8 8 L0 8 Z" fill="#ff0000"/></svg>"##;
        let png = crate::raster::encode(svg, crate::export::ExportFormat::Png, 1).unwrap();
        let traced = super::vectorize_bytes(
            &png,
            &Settings {
                quantize_k: 4,
                resolution: 8,
                ..Settings::default()
            },
        )
        .unwrap();
        assert_ne!(traced.svg, "");
    }
}
