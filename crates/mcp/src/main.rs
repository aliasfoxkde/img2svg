use base64::Engine;
use img2svg_core::export::decode_svg_or_svgz;
use img2svg_core::svg::{compact_adjacent_fills, map_path_fills, parse_color};
use img2svg_core::{export, vectorize, ExportFormat, Settings};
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

fn edit_svg(arguments: &Value) -> Result<String, String> {
    let mut svg = if let Some(raw) = arguments.get("svg").and_then(Value::as_str) {
        decode_svg_or_svgz(raw.as_bytes()).map_err(|e| e.to_string())?
    } else if let Some(encoded) = arguments.get("svgz_base64").and_then(Value::as_str) {
        if encoded.len() > MAX_IMAGE_BYTES * 4 / 3 + 8 {
            return Err("SVGZ payload must be 10 MB or smaller".into());
        }
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(encoded)
            .map_err(|_| "svgz_base64 is invalid base64".to_string())?;
        decode_svg_or_svgz(&bytes).map_err(|e| e.to_string())?
    } else {
        return Err("Provide either svg or svgz_base64".into());
    };
    let mut edited_colors = false;
    if let Some(items) = arguments.get("remove_colors").and_then(Value::as_array) {
        for item in items {
            let raw = item
                .as_str()
                .ok_or_else(|| "remove_colors entries must be hex strings".to_string())?;
            let color = parse_color(raw).ok_or_else(|| format!("Invalid hex color: {raw}"))?;
            svg = map_path_fills(&svg, |c| if c == color { None } else { Some(c) });
            edited_colors = true;
        }
    }
    if let Some(pairs) = arguments.get("merge_colors").and_then(Value::as_array) {
        for pair in pairs {
            let arr = pair
                .as_array()
                .filter(|a| a.len() == 2)
                .ok_or_else(|| "merge_colors entries must be [from, to] hex pairs".to_string())?;
            let from_s = arr[0]
                .as_str()
                .ok_or("merge_colors source must be string")?;
            let to_s = arr[1]
                .as_str()
                .ok_or("merge_colors target must be string")?;
            let from = parse_color(from_s).ok_or_else(|| format!("Invalid hex color: {from_s}"))?;
            let to = parse_color(to_s).ok_or_else(|| format!("Invalid hex color: {to_s}"))?;
            if from != to {
                svg = map_path_fills(&svg, |c| if c == from { Some(to) } else { Some(c) });
                edited_colors = true;
            }
        }
    }
    if edited_colors {
        svg = compact_adjacent_fills(&svg);
    }
    if let Some(fmt) = arguments.get("format").and_then(Value::as_str) {
        let format = ExportFormat::parse(fmt).map_err(|e| e.to_string())?;
        let bytes = export(&svg, format, 1).map_err(|e| e.to_string())?;
        return match format {
            ExportFormat::Svg
            | ExportFormat::Css
            | ExportFormat::Html
            | ExportFormat::Eps
            | ExportFormat::Dxf => String::from_utf8(bytes).map_err(|e| e.to_string()),
            _ => Ok(base64::engine::general_purpose::STANDARD.encode(bytes)),
        };
    }
    Ok(svg)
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
        },{
            "name":"edit_svg", "description":"Import an SVG or base64-encoded SVGZ, remove or merge color layers (paths, gradient stops, and rects), and export.",
            "inputSchema":{"type":"object", "properties":{
                "svg":{"type":"string", "description":"Raw SVG XML string."},
                "svgz_base64":{"type":"string", "description":"Standard base64-encoded gzip-compressed SVGZ payload (10 MB maximum)."},
                "remove_colors":{"type":"array", "items":{"type":"string"}, "description":"Hex colors (#rrggbb) to remove."},
                "merge_colors":{"type":"array", "items":{"type":"array","items":{"type":"string"},"minItems":2,"maxItems":2}, "description":"Pairs of [from, to] hex colors to merge."},
                "format":{"type":"string", "description":"Optional export format (svg, svgz, css, html, pdf, png, etc.). Defaults to svg."}
            }, "additionalProperties":false}
        }]}}),
        "tools/call" => {
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let args = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            let result = match name {
                "convert_image" => tool_result(convert(&args)),
                "edit_svg" => tool_result(edit_svg(&args)),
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
        assert_eq!(listed["result"]["tools"][1]["name"], "edit_svg");
    }

    #[test]
    fn edit_svg_tool_removes_and_merges_colors() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg"><path d="M0 0h1Z" fill="#ff0000"/><path d="M1 0h1Z" fill="#00ff00"/><path d="M2 0h1Z" fill="#0000ff"/></svg>"##;
        let res = dispatch(&json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": {
                "name": "edit_svg",
                "arguments": {
                    "svg": svg,
                    "remove_colors": ["#ff0000"],
                    "merge_colors": [["#0000ff", "#00ff00"]]
                }
            }
        }))
        .unwrap();
        let text = res["result"]["content"][0]["text"].as_str().unwrap();
        assert!(!text.contains("#ff0000"));
        assert!(!text.contains("#0000ff"));
        assert!(text.contains("#00ff00"));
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
