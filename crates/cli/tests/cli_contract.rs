use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT_DIR: AtomicUsize = AtomicUsize::new(0);
type SignatureCheck = fn(&[u8]) -> bool;
type FormatCase = (&'static str, &'static str, SignatureCheck);

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        let serial = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "img2svg-cli-contract-{}-{serial}",
            std::process::id()
        ));
        fs::create_dir(&path).expect("create isolated test directory");
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_img2svg"))
        .args(args)
        .output()
        .expect("run img2svg CLI")
}

#[test]
fn help_and_invalid_arguments_have_stable_exit_contracts() {
    let help = cli(&["--help"]);
    assert!(help.status.success());
    assert!(String::from_utf8_lossy(&help.stdout).contains("Usage: img2svg"));

    let missing_input = cli(&["--output", "out.svg"]);
    assert_eq!(missing_input.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&missing_input.stderr).contains("Missing --input"));

    let temp = TempDir::new();
    let input = temp.0.join("input.jpg");
    let output = temp.0.join("output.invalid");
    fs::write(
        &input,
        include_bytes!("../../../samples/pattern/circle-pattern.jpg"),
    )
    .expect("write input fixture");
    let unsupported = cli(&[
        "--input",
        input.to_str().expect("UTF-8 temp path"),
        "--output",
        output.to_str().expect("UTF-8 temp path"),
        "--format",
        "unsupported",
    ]);
    assert_eq!(unsupported.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&unsupported.stderr).contains("unsupported"));
    assert!(!output.exists());
}

#[test]
fn settings_file_conversion_writes_a_valid_svg() {
    let temp = TempDir::new();
    let input = temp.0.join("input.jpg");
    let output = temp.0.join("result.svg");
    let settings = temp.0.join("settings.json");
    fs::write(
        &input,
        include_bytes!("../../../samples/pattern/circle-pattern.jpg"),
    )
    .expect("write input fixture");
    fs::write(&settings, br#"{"quantize_k":3,"resolution":300}"#).expect("write settings fixture");

    let result = cli(&[
        "--input",
        input.to_str().expect("UTF-8 temp path"),
        "--output",
        output.to_str().expect("UTF-8 temp path"),
        "--settings",
        settings.to_str().expect("UTF-8 temp path"),
    ]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let svg = fs::read_to_string(output).expect("read CLI output");
    assert!(svg.starts_with("<svg"));
    assert!(svg.contains("</svg>"));
    assert!(String::from_utf8_lossy(&result.stderr).contains("Wrote "));
}

#[test]
fn layered_color_settings_file_emits_an_editable_gradient_fill() {
    let temp = TempDir::new();
    let input = temp.0.join("gradient.jpg");
    let output = temp.0.join("layered.svg");
    let settings = temp.0.join("layered-settings.json");
    fs::write(
        &input,
        include_bytes!("../../../samples/gradients/rainbow-gradient.jpg"),
    )
    .expect("write gradient fixture");
    fs::write(
        &settings,
        br#"{"tracer":"layered_color","gradient_mode":"auto"}"#,
    )
    .expect("write layered settings");

    let result = cli(&[
        "--input",
        input.to_str().expect("UTF-8 temp path"),
        "--output",
        output.to_str().expect("UTF-8 temp path"),
        "--settings",
        settings.to_str().expect("UTF-8 temp path"),
    ]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let svg = fs::read_to_string(output).expect("read layered SVG");
    assert!(svg.contains("<linearGradient "));
    assert!(svg.contains("fill=\"url(#layered-gradient-"));
}

#[test]
fn malformed_input_settings_and_output_fail_with_nonzero_status() {
    let temp = TempDir::new();
    let input = temp.0.join("malformed.jpg");
    let settings = temp.0.join("malformed.json");
    let output = temp.0.join("missing-parent").join("result.svg");
    fs::write(&input, b"not an image").expect("write malformed image");
    fs::write(&settings, b"not json").expect("write malformed settings");

    let bad_settings = cli(&[
        "--input",
        input.to_str().expect("UTF-8 temp path"),
        "--output",
        output.to_str().expect("UTF-8 temp path"),
        "--settings",
        settings.to_str().expect("UTF-8 temp path"),
    ]);
    assert_eq!(bad_settings.status.code(), Some(2));
    assert!(!bad_settings.stderr.is_empty());

    let bad_image = cli(&[
        "--input",
        input.to_str().expect("UTF-8 temp path"),
        "--output",
        output.to_str().expect("UTF-8 temp path"),
    ]);
    assert_eq!(bad_image.status.code(), Some(2));
    assert!(!bad_image.stderr.is_empty());

    let valid_input = temp.0.join("valid.jpg");
    fs::write(
        &valid_input,
        include_bytes!("../../../samples/pattern/circle-pattern.jpg"),
    )
    .expect("write input fixture");
    let output_failure = cli(&[
        "--input",
        valid_input.to_str().expect("UTF-8 temp path"),
        "--output",
        output.to_str().expect("UTF-8 temp path"),
    ]);
    assert_eq!(output_failure.status.code(), Some(2));
    assert!(!output_failure.stderr.is_empty());
    assert!(!output.exists());
}

#[test]
fn every_documented_export_format_has_a_cli_output_signature() {
    let temp = TempDir::new();
    let raster = temp.0.join("input.jpg");
    let gradient = temp.0.join("gradient.jpg");
    let settings = temp.0.join("settings.json");
    fs::write(
        &raster,
        include_bytes!("../../../samples/pattern/circle-pattern.jpg"),
    )
    .expect("write raster fixture");
    fs::write(
        &gradient,
        include_bytes!("../../../samples/gradients/orange-glow-gradient.jpg"),
    )
    .expect("write gradient fixture");
    fs::write(&settings, br#"{"quantize_k":2,"resolution":128}"#)
        .expect("write fast format-matrix settings");
    let cases: [FormatCase; 13] = [
        ("svg", "input.jpg", |bytes| bytes.starts_with(b"<svg")),
        ("svgz", "input.jpg", |bytes| bytes.starts_with(b"\x1f\x8b")),
        ("zip", "input.jpg", |bytes| bytes.starts_with(b"PK\x03\x04")),
        ("pdf", "input.jpg", |bytes| bytes.starts_with(b"%PDF")),
        ("eps", "input.jpg", |bytes| bytes.starts_with(b"%!PS-Adobe")),
        ("dxf", "input.jpg", |bytes| {
            String::from_utf8_lossy(bytes).contains("SECTION")
        }),
        ("png", "input.jpg", |bytes| {
            bytes.starts_with(b"\x89PNG\r\n\x1a\n")
        }),
        ("jpg", "input.jpg", |bytes| {
            bytes.starts_with(b"\xff\xd8\xff")
        }),
        ("webp", "input.jpg", |bytes| {
            bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP")
        }),
        ("tiff", "input.jpg", |bytes| {
            bytes.starts_with(b"II*\0") || bytes.starts_with(b"MM\0*")
        }),
        ("avif", "input.jpg", |bytes| {
            bytes.get(4..8) == Some(b"ftyp") && bytes.windows(4).any(|part| part == b"avif")
        }),
        ("css", "gradient.jpg", |bytes| {
            String::from_utf8_lossy(bytes).contains("background-image:")
        }),
        ("html", "gradient.jpg", |bytes| {
            String::from_utf8_lossy(bytes).starts_with("<!DOCTYPE html>")
        }),
    ];

    for (format, input_name, has_signature) in cases {
        let input = if input_name == "gradient.jpg" {
            &gradient
        } else {
            &raster
        };
        let output = temp.0.join(format!("result.{format}"));
        let result = cli(&[
            "--input",
            input.to_str().expect("UTF-8 temp path"),
            "--output",
            output.to_str().expect("UTF-8 temp path"),
            "--settings",
            settings.to_str().expect("UTF-8 temp path"),
            "--format",
            format,
        ]);
        assert!(
            result.status.success(),
            "{format} export failed: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        let bytes = fs::read(output).expect("read exported artifact");
        assert!(!bytes.is_empty(), "{format} output must not be empty");
        assert!(
            has_signature(&bytes),
            "{format} output has the wrong signature"
        );
    }
}
