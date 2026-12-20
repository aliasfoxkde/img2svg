use wasm_bindgen::prelude::*;

/// RGBA8 pixels decoded from an image file the browser could not decode.
#[wasm_bindgen]
pub struct DecodedImage {
    width: u32,
    height: u32,
    data: Vec<u8>,
}

#[wasm_bindgen]
impl DecodedImage {
    #[wasm_bindgen(getter)]
    pub fn width(&self) -> u32 {
        self.width
    }

    #[wasm_bindgen(getter)]
    pub fn height(&self) -> u32 {
        self.height
    }

    #[wasm_bindgen(getter)]
    pub fn data(&self) -> Vec<u8> {
        self.data.clone()
    }
}

/// Decode TIFF bytes (any subformat the `tiff` crate understands) to RGBA8.
#[wasm_bindgen]
pub fn decode_tiff(bytes: &[u8]) -> Result<DecodedImage, JsValue> {
    let image = image::load_from_memory_with_format(bytes, image::ImageFormat::Tiff)
        .map_err(|error| JsValue::from_str(&error.to_string()))?
        .to_rgba8();
    Ok(DecodedImage {
        width: image.width(),
        height: image.height(),
        data: image.into_raw(),
    })
}
