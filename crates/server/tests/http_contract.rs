use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

struct Server(Child);

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

struct HttpResponse {
    status: u16,
    headers: String,
    body: Vec<u8>,
}

fn start_server() -> (Server, SocketAddr) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("reserve a local port");
    let address = listener.local_addr().expect("read reserved port");
    drop(listener);

    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let root = manifest_dir
        .parent()
        .and_then(|path| path.parent())
        .expect("server crate lives two directories below repository root");
    let child = Command::new(env!("CARGO_BIN_EXE_img2svg-server"))
        .env("HOST", "127.0.0.1")
        .env("PORT", address.port().to_string())
        .env("IMG2SVG_ROOT", root)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("start the real HTTP server binary");
    let mut server = Server(child);

    for _ in 0..100 {
        if TcpStream::connect_timeout(&address, Duration::from_millis(100)).is_ok() {
            return (server, address);
        }
        if let Some(status) = server.0.try_wait().expect("check server startup") {
            panic!("HTTP server exited before accepting requests: {status}");
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("HTTP server did not become ready at {address}");
}

fn request(
    address: SocketAddr,
    method: &str,
    path: &str,
    content_type: Option<&str>,
    body: &[u8],
) -> HttpResponse {
    let mut stream = TcpStream::connect(address).expect("connect to local server");
    stream
        .set_read_timeout(Some(Duration::from_secs(120)))
        .expect("set bounded response timeout");
    let content_type = content_type
        .map(|value| format!("Content-Type: {value}\r\n"))
        .unwrap_or_default();
    let head = format!(
        "{method} {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n{content_type}Content-Length: {}\r\n\r\n",
        body.len()
    );
    stream
        .write_all(head.as_bytes())
        .expect("write HTTP headers");
    stream.write_all(body).expect("write HTTP body");
    let mut response = Vec::new();
    stream
        .read_to_end(&mut response)
        .expect("read complete HTTP response");
    let split = response
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .expect("HTTP response has header separator");
    let header_text = String::from_utf8_lossy(&response[..split]).into_owned();
    let status = header_text
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|value| value.parse().ok())
        .expect("HTTP status code is valid");
    HttpResponse {
        status,
        headers: header_text.to_ascii_lowercase(),
        body: response[split + 4..].to_vec(),
    }
}

#[test]
fn real_routes_cover_health_samples_conversion_and_api_errors() {
    let (_server, address) = start_server();

    let health = request(address, "GET", "/api/health", None, &[]);
    assert_eq!(health.status, 200);
    assert!(health.headers.contains("content-type: application/json"));
    assert!(String::from_utf8_lossy(&health.body).contains("\"status\":\"ok\""));

    let samples = request(address, "GET", "/api/samples", None, &[]);
    assert_eq!(samples.status, 200);
    let samples: serde_json::Value = serde_json::from_slice(&samples.body).expect("sample JSON");
    assert_eq!(samples.as_array().map(Vec::len), Some(16));

    let unknown = request(address, "GET", "/api/missing", None, &[]);
    assert_eq!(unknown.status, 404);
    let unknown: serde_json::Value = serde_json::from_slice(&unknown.body).expect("error JSON");
    assert_eq!(unknown["error"], "API endpoint not found.");

    let expired_job = request(
        address,
        "POST",
        "/api/convert",
        Some("application/json"),
        br#"{"jobId":"missing","format":"svg"}"#,
    );
    assert_eq!(expired_job.status, 404);
    assert!(String::from_utf8_lossy(&expired_job.body).contains("conversion expired"));

    let boundary = "img2svg-http-contract";
    let no_file = format!("--{boundary}--\r\n").into_bytes();
    let missing_upload = request(
        address,
        "POST",
        "/api/vectorize",
        Some(&format!("multipart/form-data; boundary={boundary}")),
        &no_file,
    );
    assert_eq!(missing_upload.status, 400);

    let mut oversized = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"large.bin\"\r\nContent-Type: application/octet-stream\r\n\r\n"
    )
    .into_bytes();
    oversized.extend(std::iter::repeat_n(0xff, 10 * 1024 * 1024 + 1));
    oversized.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    let too_large = request(
        address,
        "POST",
        "/api/vectorize",
        Some(&format!("multipart/form-data; boundary={boundary}")),
        &oversized,
    );
    assert_eq!(too_large.status, 413);

    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../samples/gradients/rainbow-gradient.jpg");
    let image = std::fs::read(fixture).expect("read checked-in JPEG fixture");
    let mut upload = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"fixture.jpg\"\r\nContent-Type: image/jpeg\r\n\r\n"
    )
    .into_bytes();
    upload.extend_from_slice(&image);
    upload.extend_from_slice(
        format!(
            "\r\n--{boundary}\r\nContent-Disposition: form-data; name=\"tracer\"\r\n\r\nlayered_color\r\n--{boundary}\r\nContent-Disposition: form-data; name=\"gradient_mode\"\r\n\r\nauto\r\n--{boundary}--\r\n"
        )
        .as_bytes(),
    );
    let created = request(
        address,
        "POST",
        "/api/vectorize",
        Some(&format!("multipart/form-data; boundary={boundary}")),
        &upload,
    );
    assert_eq!(
        created.status,
        200,
        "{}",
        String::from_utf8_lossy(&created.body)
    );
    let created: serde_json::Value = serde_json::from_slice(&created.body).expect("job JSON");
    let job = created["jobId"].as_str().expect("job id");

    let svg = request(
        address,
        "GET",
        &format!("/api/vectorize?job={job}&preview=svg"),
        None,
        &[],
    );
    assert_eq!(svg.status, 200);
    assert!(svg.headers.contains("content-type: image/svg+xml"));
    let svg_text = String::from_utf8_lossy(&svg.body);
    assert!(svg_text.starts_with("<svg"));
    assert!(svg_text.contains("<linearGradient "));

    let preview = request(
        address,
        "GET",
        &format!("/api/vectorize?job={job}&preview=1"),
        None,
        &[],
    );
    assert_eq!(preview.status, 200);
    assert!(preview.headers.contains("content-type: image/png"));
    assert!(preview.body.starts_with(b"\x89PNG\r\n\x1a\n"));

    let archive = request(
        address,
        "GET",
        &format!("/api/vectorize?job={job}"),
        None,
        &[],
    );
    assert_eq!(archive.status, 200);
    assert!(archive.headers.contains("content-type: application/zip"));
    assert!(archive.body.starts_with(b"PK\x03\x04"));
}
