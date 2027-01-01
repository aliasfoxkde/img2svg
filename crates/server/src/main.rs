use axum::body::Body;
use axum::extract::{DefaultBodyLimit, Multipart, Path, Query, Request, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{any, get, post};
use axum::{Json, Router};
use base64::Engine;
use img2svg_core::edit::unique_fills;
use img2svg_core::export::decode_svg_or_svgz;
use img2svg_core::svg::{compact_adjacent_fills, map_path_fills, parse_color};
use img2svg_core::{export, vectorize, ExportFormat, Settings};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tower_http::services::{ServeDir, ServeFile};

const JOB_TTL: Duration = Duration::from_secs(60 * 60);
const MAX_UPLOAD: usize = 10 * 1024 * 1024;
const MAX_PIXELS: u64 = 40_000_000;
const MAX_RETAINED_JOB_BYTES: usize = 64 * 1024 * 1024;
const MAX_CONCURRENT_CONVERSIONS: usize = 2;

struct Job {
    result: Vec<u8>,
    svg: String,
    preview: Vec<u8>,
    created_at: Instant,
}

#[derive(Clone)]
struct AppState {
    samples_dir: PathBuf,
    jobs: Arc<Mutex<HashMap<String, Job>>>,
    previous_sample: Arc<Mutex<Option<String>>>,
    conversions: Arc<tokio::sync::Semaphore>,
}

fn fail(status: StatusCode, message: &str) -> Response {
    (status, Json(json!({ "error": message, "detail": message }))).into_response()
}

fn cleanup(state: &AppState) {
    let mut jobs = state.jobs.lock().expect("jobs lock");
    jobs.retain(|_, job| job.created_at.elapsed() < JOB_TTL);
}

fn retain_job(jobs: &mut HashMap<String, Job>, id: String, job: Job) -> bool {
    let size = job
        .result
        .len()
        .saturating_add(job.svg.len())
        .saturating_add(job.preview.len());
    if size > MAX_RETAINED_JOB_BYTES {
        return false;
    }
    let mut retained = jobs.values().fold(0usize, |total, existing| {
        total
            .saturating_add(existing.result.len())
            .saturating_add(existing.svg.len())
            .saturating_add(existing.preview.len())
    });
    while retained.saturating_add(size) > MAX_RETAINED_JOB_BYTES {
        let Some(oldest) = jobs
            .iter()
            .min_by_key(|(_, existing)| existing.created_at)
            .map(|(oldest_id, _)| oldest_id.clone())
        else {
            break;
        };
        if let Some(removed) = jobs.remove(&oldest) {
            retained = retained.saturating_sub(
                removed
                    .result
                    .len()
                    .saturating_add(removed.svg.len())
                    .saturating_add(removed.preview.len()),
            );
        }
    }
    jobs.insert(id, job);
    true
}

async fn samples_manifest(state: &AppState) -> Result<Vec<Value>, Response> {
    let text = tokio::fs::read_to_string(state.samples_dir.join("manifest.json"))
        .await
        .map_err(|error| {
            eprintln!("sample manifest missing: {error}");
            fail(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Sample list is unavailable.",
            )
        })?;
    serde_json::from_str::<Vec<Value>>(&text)
        .map_err(|_| fail(StatusCode::INTERNAL_SERVER_ERROR, "Sample list is invalid."))
}

async fn samples_index(State(state): State<AppState>) -> Response {
    match samples_manifest(&state).await {
        Ok(manifest) => {
            let mut response = Json(manifest).into_response();
            response
                .headers_mut()
                .insert(header::CACHE_CONTROL, "no-store".parse().unwrap());
            response
        }
        Err(response) => response,
    }
}

async fn random_sample(State(state): State<AppState>) -> Response {
    let manifest = match samples_manifest(&state).await {
        Ok(manifest) => manifest,
        Err(response) => return response,
    };
    let previous = state.previous_sample.lock().expect("sample lock").clone();
    let choices: Vec<&Value> = manifest
        .iter()
        .filter(|sample| sample.get("id").and_then(Value::as_str) != previous.as_deref())
        .collect();
    let sample = choices
        .first()
        .copied()
        .or_else(|| manifest.first())
        .cloned();
    let Some(mut sample) = sample else {
        return fail(StatusCode::NOT_FOUND, "No sample images are installed.");
    };
    if let Some(id) = sample.get("id").and_then(Value::as_str) {
        *state.previous_sample.lock().expect("sample lock") = Some(id.to_string());
        sample["imageUrl"] = json!(format!("/api/samples/{}/image", urlencoding(id)));
    }
    let mut response = Json(sample).into_response();
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, "no-store".parse().unwrap());
    response
}

fn urlencoding(value: &str) -> String {
    value
        .bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (byte as char).to_string()
            }
            other => format!("%{other:02X}"),
        })
        .collect()
}

async fn sample_image(State(state): State<AppState>, Path(id): Path<String>) -> Response {
    let manifest = match samples_manifest(&state).await {
        Ok(manifest) => manifest,
        Err(response) => return response,
    };
    let Some(sample) = manifest
        .iter()
        .find(|sample| sample.get("id").and_then(Value::as_str) == Some(id.as_str()))
    else {
        return fail(StatusCode::NOT_FOUND, "Sample image not found.");
    };
    let Some(file) = sample.get("file").and_then(Value::as_str) else {
        return fail(StatusCode::NOT_FOUND, "Sample image file is missing.");
    };
    let path = state.samples_dir.join(file);
    match tokio::fs::read(&path).await {
        Ok(bytes) => {
            let mime = mime_guess::from_path(&path).first_or_octet_stream();
            let mut response = Response::new(Body::from(bytes));
            response
                .headers_mut()
                .insert(header::CONTENT_TYPE, mime.to_string().parse().unwrap());
            response.headers_mut().insert(
                header::CACHE_CONTROL,
                "public, max-age=3600".parse().unwrap(),
            );
            response
        }
        Err(error) => {
            eprintln!("sample image missing: {error}");
            fail(StatusCode::NOT_FOUND, "Sample image file is missing.")
        }
    }
}

fn parse_settings(fields: &HashMap<String, String>) -> Result<Settings, String> {
    let mut value = serde_json::to_value(Settings::default()).expect("settings serialize");
    let object = value.as_object_mut().expect("settings object");
    for (name, raw) in fields {
        if !object.contains_key(name) {
            return Err(format!("Unknown setting: {name}"));
        }
        let parsed = serde_json::from_str(raw).unwrap_or_else(|_| Value::String(raw.clone()));
        object.insert(name.clone(), parsed);
    }
    serde_json::from_value::<Settings>(value)
        .map(|settings| settings.clamped())
        .map_err(|_| "Invalid setting value.".to_string())
}

#[derive(Deserialize)]
struct VectorizeQuery {
    classify: Option<String>,
}

async fn vectorize_upload(
    State(state): State<AppState>,
    Query(query): Query<VectorizeQuery>,
    mut multipart: Multipart,
) -> Response {
    cleanup(&state);
    let mut file: Option<Vec<u8>> = None;
    let mut fields = HashMap::new();
    loop {
        match multipart.next_field().await {
            Ok(Some(field)) => {
                let name = field.name().unwrap_or_default().to_string();
                if name == "file" {
                    match field.bytes().await {
                        Ok(bytes) => {
                            if bytes.len() > MAX_UPLOAD {
                                return fail(
                                    StatusCode::PAYLOAD_TOO_LARGE,
                                    "Images must be 10 MB or smaller.",
                                );
                            }
                            file = Some(bytes.to_vec());
                        }
                        Err(_) => return fail(StatusCode::BAD_REQUEST, "Invalid request."),
                    }
                } else if let Ok(text) = field.text().await {
                    fields.insert(name, text);
                }
            }
            Ok(None) => break,
            Err(_) => {
                return fail(
                    StatusCode::PAYLOAD_TOO_LARGE,
                    "Images must be 10 MB or smaller.",
                )
            }
        }
    }
    let Some(file) = file else {
        return fail(StatusCode::BAD_REQUEST, "Choose an image to convert.");
    };
    let permit = match state.conversions.clone().try_acquire_owned() {
        Ok(permit) => permit,
        Err(_) => {
            return fail(
                StatusCode::SERVICE_UNAVAILABLE,
                "Conversion capacity is busy. Try again shortly.",
            )
        }
    };
    let decoded = tokio::task::spawn_blocking(move || img2svg_core::decode(&file)).await;
    let image = match decoded {
        Ok(Ok(image)) => image,
        Ok(Err(_)) => {
            return fail(
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                "The uploaded file is not a supported image.",
            )
        }
        Err(_) => {
            return fail(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Image decode task failed.",
            )
        }
    };
    if image.width as u64 * image.height as u64 > MAX_PIXELS {
        return fail(
            StatusCode::PAYLOAD_TOO_LARGE,
            "Image dimensions exceed the 40 megapixel limit.",
        );
    }
    if query.classify.as_deref() == Some("1") {
        return Json(json!({ "imageType": "artwork", "photoScore": 0 })).into_response();
    }
    let settings = match parse_settings(&fields) {
        Ok(settings) => settings,
        Err(message) => return fail(StatusCode::BAD_REQUEST, &message),
    };
    let processed = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let traced = vectorize(image, &settings).map_err(|error| {
            eprintln!("vectorize failed: {error}");
            "Could not read or trace this image. Try a PNG, JPEG, or WebP file."
        })?;
        let result = export(&traced.svg, ExportFormat::Zip, 1)
            .map_err(|_| "Could not create the conversion archive.")?;
        let preview = export(&traced.svg, ExportFormat::Png, 1)
            .map_err(|_| "Could not create the conversion preview.")?;
        Ok::<_, &'static str>((traced.svg, result, preview))
    })
    .await;
    let (svg, result, preview) = match processed {
        Ok(Ok(output)) => output,
        Ok(Err(message)) if message.starts_with("Image dimensions") => {
            return fail(StatusCode::PAYLOAD_TOO_LARGE, message);
        }
        Ok(Err(message)) => return fail(StatusCode::UNPROCESSABLE_ENTITY, message),
        Err(_) => return fail(StatusCode::INTERNAL_SERVER_ERROR, "Conversion task failed."),
    };
    let job_id = uuid::Uuid::new_v4().to_string();
    let mut jobs = state.jobs.lock().expect("jobs lock");
    let retained = retain_job(
        &mut jobs,
        job_id.clone(),
        Job {
            result,
            svg,
            preview,
            created_at: Instant::now(),
        },
    );
    if !retained {
        return fail(
            StatusCode::PAYLOAD_TOO_LARGE,
            "Conversion output exceeds the server retention limit.",
        );
    }
    Json(json!({ "jobId": job_id, "imageType": "artwork", "photoScore": 0 })).into_response()
}

#[derive(Deserialize, Default)]
struct JobQuery {
    job: Option<String>,
    preview: Option<String>,
    download: Option<String>,
    format: Option<String>,
}

async fn vectorize_result(
    State(state): State<AppState>,
    Query(query): Query<JobQuery>,
) -> Response {
    cleanup(&state);
    let job_id = query.job.unwrap_or_default();
    let jobs = state.jobs.lock().expect("jobs lock");
    let Some(job) = jobs.get(&job_id) else {
        return fail(
            StatusCode::NOT_FOUND,
            "This conversion expired. Please run it again.",
        );
    };
    if query.preview.as_deref() == Some("svg") {
        return (
            [
                (header::CONTENT_TYPE, "image/svg+xml; charset=utf-8"),
                (
                    header::CONTENT_DISPOSITION,
                    &format!("inline; filename=\"{}_IMG2SVG.svg\"", date_stamp()),
                ),
            ],
            job.svg.clone(),
        )
            .into_response();
    }
    if query.download.as_deref() == Some("svg") || query.format.as_deref() == Some("svg") {
        return (
            [
                (header::CONTENT_TYPE, "image/svg+xml; charset=utf-8"),
                (
                    header::CONTENT_DISPOSITION,
                    &format!("attachment; filename=\"{}_IMG2SVG.svg\"", date_stamp()),
                ),
            ],
            job.svg.clone(),
        )
            .into_response();
    }
    if query.preview.as_deref() == Some("1") {
        return ([(header::CONTENT_TYPE, "image/png")], job.preview.clone()).into_response();
    }
    (
        [
            (header::CONTENT_TYPE, "application/zip"),
            (
                header::CONTENT_DISPOSITION,
                &format!("inline; filename=\"{}_IMG2SVG.zip\"", date_stamp()),
            ),
        ],
        job.result.clone(),
    )
        .into_response()
}

#[derive(Deserialize)]
struct ConvertRequest {
    #[serde(rename = "jobId")]
    job_id: String,
    format: String,
}

async fn convert(State(state): State<AppState>, Json(body): Json<ConvertRequest>) -> Response {
    cleanup(&state);
    let jobs = state.jobs.lock().expect("jobs lock");
    let Some(job) = jobs.get(&body.job_id) else {
        return fail(
            StatusCode::NOT_FOUND,
            "This conversion expired. Please run it again.",
        );
    };
    let format = match ExportFormat::parse(&body.format) {
        Ok(format) => format,
        Err(error) => return fail(StatusCode::BAD_REQUEST, &error.to_string()),
    };
    match export(&job.svg, format, 1) {
        Ok(bytes) => (
            [
                (header::CONTENT_TYPE, format.mime()),
                (
                    header::CONTENT_DISPOSITION,
                    &format!(
                        "attachment; filename=\"{}_IMG2SVG.{}\"",
                        date_stamp(),
                        format.extension()
                    ),
                ),
            ],
            bytes,
        )
            .into_response(),
        Err(error) => fail(StatusCode::BAD_REQUEST, &error.to_string()),
    }
}

/// `YYYYMMDD_mmss` in UTC, matching the browser's export names.
fn date_stamp() -> String {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
    let days = (seconds / 86_400) as i64;
    let rem = seconds % 86_400;
    let (year, month, day) = civil_from_days(days);
    format!(
        "{:04}{:02}{:02}_{:02}{:02}",
        year,
        month,
        day,
        rem / 60,
        rem % 60
    )
}

/// Howard Hinnant's days-to-civil-date algorithm.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if month <= 2 { y + 1 } else { y }, month, day)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct EditSvgRequest {
    svg: Option<String>,
    svgz_base64: Option<String>,
    #[serde(default)]
    remove_colors: Vec<String>,
    #[serde(default)]
    merge_colors: Vec<[String; 2]>,
    format: Option<String>,
    scale: Option<u32>,
}

async fn edit_svg(Json(body): Json<EditSvgRequest>) -> Response {
    let mut svg = match (body.svg, body.svgz_base64) {
        (Some(raw), _) => match decode_svg_or_svgz(raw.as_bytes()) {
            Ok(decoded) => decoded,
            Err(err) => return fail(StatusCode::UNPROCESSABLE_ENTITY, &err.to_string()),
        },
        (None, Some(encoded)) => {
            if encoded.len() > MAX_UPLOAD * 4 / 3 + 8 {
                return fail(StatusCode::PAYLOAD_TOO_LARGE, "SVGZ payload exceeds 10 MB.");
            }
            let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(&encoded) else {
                return fail(StatusCode::BAD_REQUEST, "svgzBase64 is invalid base64.");
            };
            match decode_svg_or_svgz(&bytes) {
                Ok(decoded) => decoded,
                Err(err) => return fail(StatusCode::UNPROCESSABLE_ENTITY, &err.to_string()),
            }
        }
        (None, None) => {
            return fail(
                StatusCode::BAD_REQUEST,
                "Provide either `svg` or `svgzBase64`.",
            );
        }
    };
    let mut edited_colors = false;
    for raw in &body.remove_colors {
        let Some(color) = parse_color(raw) else {
            return fail(StatusCode::BAD_REQUEST, &format!("Invalid color: {raw}"));
        };
        svg = map_path_fills(&svg, |c| if c == color { None } else { Some(c) });
        edited_colors = true;
    }
    for [from_s, to_s] in &body.merge_colors {
        let (Some(from), Some(to)) = (parse_color(from_s), parse_color(to_s)) else {
            return fail(
                StatusCode::BAD_REQUEST,
                &format!("Invalid merge pair: {from_s} -> {to_s}"),
            );
        };
        if from != to {
            svg = map_path_fills(&svg, |c| if c == from { Some(to) } else { Some(c) });
            edited_colors = true;
        }
    }
    if edited_colors {
        svg = compact_adjacent_fills(&svg);
    }
    if let Some(fmt_name) = body.format {
        let format = match ExportFormat::parse(&fmt_name) {
            Ok(format) => format,
            Err(err) => return fail(StatusCode::BAD_REQUEST, &err.to_string()),
        };
        let scale = body.scale.unwrap_or(1).clamp(1, 8);
        return match export(&svg, format, scale) {
            Ok(bytes) => (
                [
                    (header::CONTENT_TYPE, format.mime().to_string()),
                    (
                        header::CONTENT_DISPOSITION,
                        format!(
                            "attachment; filename=\"{}_IMG2SVG.{}\"",
                            date_stamp(),
                            format.extension()
                        ),
                    ),
                ],
                bytes,
            )
                .into_response(),
            Err(err) => fail(StatusCode::BAD_REQUEST, &err.to_string()),
        };
    }
    let colors: Vec<String> = unique_fills(&svg)
        .into_iter()
        .map(|c| format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]))
        .collect();
    Json(json!({ "svg": svg, "colors": colors })).into_response()
}

async fn track() -> StatusCode {
    StatusCode::NO_CONTENT
}

async fn health() -> Json<Value> {
    Json(json!({"status":"ok", "service":"img2svg", "version":env!("CARGO_PKG_VERSION")}))
}

async fn api_not_found(_request: Request) -> Response {
    fail(StatusCode::NOT_FOUND, "API endpoint not found.")
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt().init();

    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(3000);
    let host: std::net::IpAddr = std::env::var("HOST")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST));
    let root = PathBuf::from(std::env::var("IMG2SVG_ROOT").unwrap_or_else(|_| ".".into()));
    let samples_dir = root.join("samples");
    let configured_site = std::env::var("IMG2SVG_SITE").ok().map(PathBuf::from);
    let site_dir = configured_site.unwrap_or_else(|| {
        let built = root.join("crates/web/dist");
        if built.exists() {
            built
        } else {
            root.join("crates/web")
        }
    });

    let state = AppState {
        samples_dir,
        jobs: Arc::new(Mutex::new(HashMap::new())),
        previous_sample: Arc::new(Mutex::new(None)),
        conversions: Arc::new(tokio::sync::Semaphore::new(MAX_CONCURRENT_CONVERSIONS)),
    };

    let index = site_dir.join("index.html");
    let static_files = ServeDir::new(&site_dir).fallback(ServeFile::new(index));

    let app = Router::new()
        .route("/api/health", get(health))
        .route("/api/v1/health", get(health))
        .route("/api/samples", get(samples_index))
        .route("/api/sample", get(random_sample))
        .route("/api/samples/{id}/image", get(sample_image))
        .route(
            "/api/vectorize",
            get(vectorize_result).post(vectorize_upload),
        )
        .route(
            "/api/v1/vectorize",
            get(vectorize_result).post(vectorize_upload),
        )
        .route("/api/convert", post(convert))
        .route("/api/v1/convert", post(convert))
        .route("/api/edit-svg", post(edit_svg))
        .route("/api/v1/edit-svg", post(edit_svg))
        .route("/api/track", post(track))
        .route("/api/{*rest}", any(api_not_found))
        .layer(DefaultBodyLimit::max(MAX_UPLOAD + 2 * 1024 * 1024))
        .with_state(state)
        .fallback_service(static_files);

    let listener = tokio::net::TcpListener::bind((host, port)).await?;
    tracing::info!("img2svg server listening on http://{host}:{port}");
    axum::serve(listener, app).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{parse_settings, retain_job, Job, MAX_RETAINED_JOB_BYTES};
    use std::collections::HashMap;
    use std::time::{Duration, Instant};

    fn job(bytes: usize) -> Job {
        Job {
            result: vec![0; bytes],
            svg: String::new(),
            preview: Vec::new(),
            created_at: Instant::now(),
        }
    }

    #[test]
    fn multipart_settings_accept_core_fields_and_clamp_values() {
        let fields = HashMap::from([
            ("quantize_k".into(), "12".into()),
            ("resolution".into(), "1200".into()),
            ("palette_mode".into(), "vivid".into()),
            ("gradient_mode".into(), "radial".into()),
            ("region_gradients".into(), "true".into()),
        ]);
        let settings = parse_settings(&fields).unwrap();
        assert_eq!(settings.quantize_k, 12);
        assert_eq!(settings.resolution, 1200);
        assert_eq!(settings.palette_mode, img2svg_core::PaletteMode::Vivid);
        assert_eq!(settings.gradient_mode, img2svg_core::GradientMode::Radial);
        assert!(settings.region_gradients);
    }

    #[test]
    fn multipart_settings_reject_unknown_or_malformed_fields() {
        let unknown = HashMap::from([("typo".into(), "1".into())]);
        assert!(parse_settings(&unknown)
            .unwrap_err()
            .contains("Unknown setting"));
        let malformed = HashMap::from([("resolution".into(), "nope".into())]);
        assert!(parse_settings(&malformed).is_err());
    }

    #[test]
    fn retained_jobs_are_bounded_and_evict_oldest_first() {
        let mut jobs = HashMap::new();
        let mut old = job(MAX_RETAINED_JOB_BYTES - 8);
        old.created_at = Instant::now() - Duration::from_secs(10);
        assert!(retain_job(&mut jobs, "old".into(), old));
        assert!(retain_job(&mut jobs, "new".into(), job(16)));
        assert!(!jobs.contains_key("old"));
        assert!(jobs.contains_key("new"));
        assert!(!retain_job(
            &mut jobs,
            "too-large".into(),
            job(MAX_RETAINED_JOB_BYTES + 1)
        ));
    }
}
