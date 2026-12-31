use base64::Engine;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::thread;

#[test]
fn stdio_transcript_covers_lifecycle_notifications_errors_and_conversion() {
    let image = include_bytes!("../../../samples/gradients/rainbow-gradient.jpg");
    let encoded = base64::engine::general_purpose::STANDARD.encode(image);
    let transcript = [
        json!({"jsonrpc":"2.0","id":1,"method":"initialize"}).to_string(),
        json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}).to_string(),
        json!({"jsonrpc":"2.0","id":3,"method":"ping"}).to_string(),
        json!({"jsonrpc":"2.0","method":"ping"}).to_string(),
        json!({"jsonrpc":"2.0","id":4,"method":"missing"}).to_string(),
        json!({"jsonrpc":"2.0","id":5,"method":"tools/call","params":{
            "name":"convert_image","arguments":{"image_base64":encoded,"settings":{"tracer":"layered_color","gradient_mode":"auto"}}
        }})
        .to_string(),
        "{".to_string(),
    ]
    .join("\n");

    let mut child = Command::new(env!("CARGO_BIN_EXE_img2svg-mcp"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("start MCP executable");
    let mut stdout = child.stdout.take().expect("capture protocol output");
    let reader = thread::spawn(move || {
        let mut output = Vec::new();
        stdout
            .read_to_end(&mut output)
            .expect("read protocol output");
        output
    });
    child
        .stdin
        .take()
        .expect("open protocol input")
        .write_all(transcript.as_bytes())
        .expect("write transcript");

    let output = child.wait_with_output().expect("wait for MCP process");
    assert!(output.status.success());
    let stdout = reader.join().expect("join output reader");
    let responses: Vec<Value> = String::from_utf8(stdout)
        .expect("MCP stdout is UTF-8")
        .lines()
        .map(|line| serde_json::from_str(line).expect("each output line is JSON"))
        .collect();
    assert_eq!(responses.len(), 6, "notifications must not emit a response");
    assert_eq!(responses[0]["id"], 1);
    assert_eq!(responses[0]["result"]["serverInfo"]["name"], "img2svg");
    assert_eq!(responses[1]["result"]["tools"][0]["name"], "convert_image");
    assert_eq!(responses[2]["id"], 3);
    assert_eq!(responses[3]["error"]["code"], -32601);
    assert_eq!(responses[4]["id"], 5);
    let svg = responses[4]["result"]["content"][0]["text"]
        .as_str()
        .expect("conversion result contains SVG text");
    assert!(svg.starts_with("<svg"));
    assert!(svg.contains("</svg>"));
    assert!(svg.contains("<linearGradient "));
    assert_eq!(responses[5]["error"]["code"], -32700);
}
