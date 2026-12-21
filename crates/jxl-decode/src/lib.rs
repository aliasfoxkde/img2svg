use wasm_bindgen::prelude::*;

/// RGBA8 pixels decoded from a JPEG XL file.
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

/// Decode JPEG XL codestream or container bytes to RGBA8.
#[wasm_bindgen]
pub fn decode_jxl(bytes: &[u8]) -> Result<DecodedImage, JsValue> {
    use jxl_oxide::PixelFormat;
    let image = jxl_oxide::JxlImage::builder()
        .read(bytes)
        .map_err(|error| JsValue::from_str(&error.to_string()))?;
    let width = image.width();
    let height = image.height();
    let format = image.pixel_format();
    let render = image
        .render_frame(0)
        .map_err(|error| JsValue::from_str(&error.to_string()))?;
    let frame = render.image_all_channels();
    let channels = frame.channels();
    let buffer = frame.buf();
    if width == 0 || height == 0 || buffer.len() < width as usize * height as usize * channels {
        return Err(JsValue::from_str("The JPEG XL frame is incomplete."));
    }
    let to_byte = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    let mut data = Vec::with_capacity(width as usize * height as usize * 4);
    for pixel in buffer.chunks_exact(channels) {
        let (red, green, blue, alpha) = match format {
            PixelFormat::Gray => (pixel[0], pixel[0], pixel[0], 1.0),
            PixelFormat::Graya => (pixel[0], pixel[0], pixel[0], pixel[1]),
            PixelFormat::Rgb => (pixel[0], pixel[1], pixel[2], 1.0),
            PixelFormat::Rgba => (pixel[0], pixel[1], pixel[2], pixel[3]),
            PixelFormat::Cmyk | PixelFormat::Cmyka => {
                let black = pixel[3];
                (
                    (1.0 - pixel[0]) * (1.0 - black),
                    (1.0 - pixel[1]) * (1.0 - black),
                    (1.0 - pixel[2]) * (1.0 - black),
                    if format == PixelFormat::Cmyka {
                        pixel[4]
                    } else {
                        1.0
                    },
                )
            }
        };
        data.extend_from_slice(&[to_byte(red), to_byte(green), to_byte(blue), to_byte(alpha)]);
    }
    Ok(DecodedImage {
        width,
        height,
        data,
    })
}
