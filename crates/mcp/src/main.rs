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

fn parse_message(line: &str) -> Result<Value, Value> {
    serde_json::from_str(line).map_err(|_| {
        json!({
            "jsonrpc": "2.0",
            "id": null,
            "error": {"code": -32700, "message": "Parse error"}
        })
    })
}

fn main() -> io::Result<()> {
    let stdin = io::stdin();
    let mut stdout = io::BufWriter::new(io::stdout().lock());
    for line in stdin.lock().lines() {
        let line = line?;
        let request: Value = match parse_message(&line) {
            Ok(value) => value,
            Err(response) => {
                serde_json::to_writer(&mut stdout, &response)?;
                stdout.write_all(b"\n")?;
                stdout.flush()?;
                continue;
            }
        };
        if let Some(response) = dispatch(&request) {
            serde_json::to_writer(&mut stdout, &response)?;
            stdout.write_all(b"\n")?;
            stdout.flush()?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{dispatch, parse_message, tool_result};
    use serde_json::json;

    #[test]
    fn initialize_and_list_advertise_the_conversion_tool() {
        let initialized = dispatch(&json!({"jsonrpc":"2.0","id":1,"method":"initialize"})).unwrap();
        assert_eq!(initialized["result"]["serverInfo"]["name"], "img2svg");
        let listed = dispatch(&json!({"jsonrpc":"2.0","id":2,"method":"tools/list"})).unwrap();
        assert_eq!(listed["result"]["tools"][0]["name"], "convert_image");
    }

    #[test]
    fn notifications_are_silent_and_unknown_methods_use_json_rpc_error() {
        assert!(dispatch(&json!({"jsonrpc":"2.0","method":"ping"})).is_none());
        let response = dispatch(&json!({"jsonrpc":"2.0","id":"x","method":"missing"})).unwrap();
        assert_eq!(response["error"]["code"], -32601);
    }

    #[test]
    fn conversion_validation_and_unknown_tools_return_tool_errors() {
        let invalid = tool_result(super::convert(&json!({"image_base64":"%%%"})));
        assert_eq!(invalid["isError"], true);
        let response = dispatch(&json!({"jsonrpc":"2.0","id":3,"method":"tools/call",
            "params":{"name":"unknown","arguments":{}}}))
        .unwrap();
        assert_eq!(response["result"]["isError"], true);
    }

    #[test]
    fn malformed_protocol_lines_receive_a_parse_error_response() {
        let response = parse_message("{").unwrap_err();
        assert_eq!(response["error"]["code"], -32700);
        assert_eq!(response["id"], serde_json::Value::Null);
    }
}
