use base64::Engine;
use img2svg_core::{vectorize, Settings};
use serde_json::{json, Value};
use std::io::{self, BufRead, Write};

const MAX_IMAGE_BYTES: usize = 10 * 1024 * 1024;
const MAX_PIXELS: u64 = 40_000_000;

fn tool_result(svg: Result<String, String>) -> Value {
    match svg {
        Ok(text) => json!({"content": [{"type": "text", "text": text}]}),
        Err(message) => json!({"content": [{"type": "text", "text": message}], "isError": true}),
    }
}

fn convert(arguments: &Value) -> Result<String, String> {
    let encoded = arguments
        .get("image_base64")
        .and_then(Value::as_str)
        .ok_or_else(|| "image_base64 must be a base64-encoded image string".to_string())?;
    if encoded.len() > MAX_IMAGE_BYTES * 4 / 3 + 8 {
        return Err("Image must be 10 MB or smaller".into());
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .map_err(|_| "image_base64 is invalid base64".to_string())?;
    if bytes.len() > MAX_IMAGE_BYTES {
        return Err("Image must be 10 MB or smaller".into());
    }
    let settings = match arguments.get("settings") {
        Some(value) => serde_json::from_value::<Settings>(value.clone())
            .map_err(|e| format!("Invalid settings: {e}"))?
            .clamped(),
        None => Settings::default(),
    };
    let image =
        img2svg_core::decode(&bytes).map_err(|_| "Unsupported or invalid image".to_string())?;
    if image.width as u64 * image.height as u64 > MAX_PIXELS {
        return Err("Image dimensions exceed 40 megapixels".into());
    }
    vectorize(image, &settings)
        .map(|traced| traced.svg)
        .map_err(|e| e.to_string())
}

fn dispatch(request: &Value) -> Option<Value> {
    let id = request.get("id")?.clone();
    let method = request.get("method").and_then(Value::as_str).unwrap_or("");
    let params = request.get("params").cloned().unwrap_or_else(|| json!({}));
    let response = match method {
        "initialize" => json!({"jsonrpc":"2.0", "id":id, "result": {
            "protocolVersion":"2025-06-18", "capabilities":{"tools":{}},
            "serverInfo":{"name":"img2svg","version":env!("CARGO_PKG_VERSION")}
        }}),
        "ping" => json!({"jsonrpc":"2.0", "id":id, "result":{}}),
        "tools/list" => json!({"jsonrpc":"2.0", "id":id, "result":{"tools":[{
            "name":"convert_image", "description":"Trace a base64-encoded raster image into SVG using img2svg-core.",
            "inputSchema":{"type":"object", "properties":{
                "image_base64":{"type":"string", "description":"Standard base64-encoded PNG, JPEG, GIF, WebP, or TIFF image (10 MB maximum)."},
                "settings":{"type":"object", "description":"Optional img2svg-core Settings object; omitted fields use defaults."}
            }, "required":["image_base64"], "additionalProperties":false}
        }]}}),
        "tools/call" => {
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let args = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            let result = match name {
                "convert_image" => tool_result(convert(&args)),
                _ => {
                    json!({"content":[{"type":"text","text":format!("Unknown tool: {name}")}],"isError":true})
                }
            };
            json!({"jsonrpc":"2.0", "id":id, "result":result})
        }
        _ => {
            json!({"jsonrpc":"2.0", "id":id, "error":{"code":-32601,"message":"Method not found"}})
        }
    };
    Some(response)
}

fn main() -> io::Result<()> {
    let stdin = io::stdin();
    let mut stdout = io::BufWriter::new(io::stdout().lock());
    for line in stdin.lock().lines() {
        let line = line?;
        let request: Value = match serde_json::from_str(&line) {
            Ok(value) => value,
            Err(_) => continue,
        };
        if let Some(response) = dispatch(&request) {
            serde_json::to_writer(&mut stdout, &response)?;
            stdout.write_all(b"\n")?;
            stdout.flush()?;
        }
    }
    Ok(())
}
