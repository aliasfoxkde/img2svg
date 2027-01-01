mod editor;
mod share;

use share::{
    copy_svg_css, copy_svg_html, firecraft_bridge_limit_error, firecraft_direct_url,
    output_svg_name, qr_png_data_url, qr_svg_for_url, svg_data_uri,
};

use img2svg_core::auto::suggest_settings;
use img2svg_core::edit::{apply_edits, unique_fills, Adjustments, LayerEdit};
use img2svg_core::mask::{erode, grow, grow_within};
use img2svg_core::svg::parse_color;
use img2svg_core::{export, ExportFormat, PaletteMode, RgbaImage, Settings};
use leptos::html;
use leptos::prelude::*;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{spawn_local, JsFuture};

const PLACEHOLDER: &str = "data:image/gif;base64,R0lGODlhAQABAAD/ACwAAAAAAQABAAACADs=";
const MAX_FILE_SIZE: f64 = 10.0 * 1024.0 * 1024.0;
const MAX_TRACE_RESOLUTION: u32 = 1500;

fn quantizer_name(value: img2svg_core::settings::Quantizer) -> &'static str {
    match value {
        img2svg_core::settings::Quantizer::Histogram => "histogram",
        img2svg_core::settings::Quantizer::Kmeans => "kmeans",
        img2svg_core::settings::Quantizer::Oklab => "oklab",
    }
}

fn parse_quantizer(value: &str) -> img2svg_core::settings::Quantizer {
    match value {
        "kmeans" => img2svg_core::settings::Quantizer::Kmeans,
        "oklab" => img2svg_core::settings::Quantizer::Oklab,
        _ => img2svg_core::settings::Quantizer::Histogram,
    }
}

fn palette_mode_name(value: PaletteMode) -> &'static str {
    match value {
        PaletteMode::Balanced => "balanced",
        PaletteMode::Vivid => "vivid",
        PaletteMode::Minimal => "minimal",
    }
}

fn parse_palette_mode(value: &str) -> PaletteMode {
    match value {
        "vivid" => PaletteMode::Vivid,
        "minimal" => PaletteMode::Minimal,
        _ => PaletteMode::Balanced,
    }
}

fn install_pwa_file_handler<C, D>(choose: C, detect: D)
where
    C: Fn(web_sys::Blob, String, f64) + Clone + 'static,
    D: Fn(web_sys::Blob) + Clone + 'static,
{
    let Ok(launch_queue) = js_sys::Reflect::get(&window(), &JsValue::from_str("launchQueue"))
    else {
        return;
    };
    if launch_queue.is_null() || launch_queue.is_undefined() {
        return;
    }
    let Ok(set_consumer) = js_sys::Reflect::get(&launch_queue, &JsValue::from_str("setConsumer"))
    else {
        return;
    };
    let Ok(set_consumer) = set_consumer.dyn_into::<js_sys::Function>() else {
        return;
    };
    let callback = Closure::wrap(Box::new(move |params: JsValue| {
        let Ok(files) = js_sys::Reflect::get(&params, &JsValue::from_str("files")) else {
            return;
        };
        let Ok(files) = files.dyn_into::<js_sys::Array>() else {
            return;
        };
        if files.length() == 0 {
            return;
        }
        let handle = files.get(0);
        let Ok(get_file) = js_sys::Reflect::get(&handle, &JsValue::from_str("getFile")) else {
            return;
        };
        let Ok(get_file) = get_file.dyn_into::<js_sys::Function>() else {
            return;
        };
        let Ok(file_promise) = get_file.call0(&handle) else {
            return;
        };
        let choose = choose.clone();
        let detect = detect.clone();
        spawn_local(async move {
            if let Ok(file) = JsFuture::from(js_sys::Promise::from(file_promise)).await {
                let name = js_sys::Reflect::get(&file, &JsValue::from_str("name"))
                    .ok()
                    .and_then(|value| value.as_string())
                    .unwrap_or_else(|| "Opened image".to_string());
                let file: web_sys::File = file.unchecked_into();
                let size = web_sys::Blob::size(file.unchecked_ref::<web_sys::Blob>());
                let blob: web_sys::Blob = file.unchecked_into();
                choose(blob.clone(), name, size);
                detect(blob);
            }
        });
    }) as Box<dyn FnMut(JsValue)>);
    let _ = set_consumer.call1(&launch_queue, callback.as_ref());
    callback.forget();
}

fn window() -> web_sys::Window {
    web_sys::window().expect("a browser window")
}

fn document() -> web_sys::Document {
    web_sys::Window::document(&window()).expect("a document")
}

fn system_prefers_dark() -> bool {
    web_sys::Window::match_media(&window(), "(prefers-color-scheme: dark)")
        .ok()
        .flatten()
        .map(|query| web_sys::MediaQueryList::matches(&query))
        .unwrap_or(true)
}

fn blob_from_bytes(bytes: &[u8], mime: &str) -> Result<web_sys::Blob, JsValue> {
    let array = js_sys::Uint8Array::from(bytes);
    let parts = js_sys::Array::new();
    parts.push(&array);
    let options = web_sys::BlobPropertyBag::new();
    web_sys::BlobPropertyBag::set_type(&options, mime);
    web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &options)
}

fn blob_from_text(text: &str, mime: &str) -> Result<web_sys::Blob, JsValue> {
    let parts = js_sys::Array::new();
    parts.push(&JsValue::from_str(text));
    let options = web_sys::BlobPropertyBag::new();
    web_sys::BlobPropertyBag::set_type(&options, mime);
    web_sys::Blob::new_with_str_sequence_and_options(&parts, &options)
}

fn download_blob(blob: &web_sys::Blob, filename: &str) {
    let Ok(url) = web_sys::Url::create_object_url_with_blob(blob) else {
        return;
    };
    let Ok(element) = web_sys::Document::create_element(&document(), "a") else {
        return;
    };
    let Ok(anchor) = element.dyn_into::<web_sys::HtmlAnchorElement>() else {
        return;
    };
    web_sys::HtmlAnchorElement::set_href(&anchor, &url);
    web_sys::HtmlAnchorElement::set_download(&anchor, filename);
    web_sys::HtmlElement::click(anchor.unchecked_ref::<web_sys::HtmlElement>());
    let revoke = Closure::once_into_js(move || {
        let _ = web_sys::Url::revoke_object_url(&url);
    });
    let _ = web_sys::Window::set_timeout_with_callback_and_timeout_and_arguments_0(
        &window(),
        revoke.unchecked_ref::<js_sys::Function>(),
        1000,
    );
}

fn focus_source_context_menu() {
    let callback = Closure::once_into_js(|| {
        if let Ok(Some(element)) =
            web_sys::Document::query_selector(&document(), "#sourceContextMenu button")
        {
            if let Ok(button) = element.dyn_into::<web_sys::HtmlElement>() {
                let _ = web_sys::HtmlElement::focus(&button);
            }
        }
    });
    let _ = web_sys::Window::set_timeout_with_callback_and_timeout_and_arguments_0(
        &window(),
        callback.unchecked_ref::<js_sys::Function>(),
        0,
    );
}

fn focus_source_drop() {
    let callback = Closure::once_into_js(|| {
        if let Some(element) = web_sys::Document::get_element_by_id(&document(), "drop") {
            if let Ok(drop) = element.dyn_into::<web_sys::HtmlElement>() {
                let _ = web_sys::HtmlElement::focus(&drop);
            }
        }
    });
    let _ = web_sys::Window::set_timeout_with_callback_and_timeout_and_arguments_0(
        &window(),
        callback.unchecked_ref::<js_sys::Function>(),
        0,
    );
}

async fn fetch_response(url: &str) -> Result<web_sys::Response, String> {
    let promise = web_sys::Window::fetch_with_str(&window(), url);
    let value = JsFuture::from(promise)
        .await
        .map_err(|_| "The network request failed.".to_string())?;
    let response = value
        .dyn_into::<web_sys::Response>()
        .map_err(|_| "The network request failed.".to_string())?;
    if !web_sys::Response::ok(&response) {
        return Err(format!(
            "Request failed with status {}.",
            web_sys::Response::status(&response)
        ));
    }
    Ok(response)
}

async fn fetch_text(url: &str) -> Result<String, String> {
    let response = fetch_response(url).await?;
    let promise = web_sys::Response::text(&response)
        .map_err(|_| "The response could not be read.".to_string())?;
    let value = JsFuture::from(promise)
        .await
        .map_err(|_| "The response could not be read.".to_string())?;
    value
        .as_string()
        .ok_or_else(|| "The response could not be read.".to_string())
}

async fn fetch_bytes(url: &str) -> Result<(String, Vec<u8>), String> {
    let response = fetch_response(url).await?;
    let headers = web_sys::Response::headers(&response);
    let mime = web_sys::Headers::get(&headers, "content-type")
        .ok()
        .flatten()
        .unwrap_or_default();
    let promise = web_sys::Response::array_buffer(&response)
        .map_err(|_| "The response could not be read.".to_string())?;
    let value = JsFuture::from(promise)
        .await
        .map_err(|_| "The response could not be read.".to_string())?;
    Ok((mime, js_sys::Uint8Array::new(&value).to_vec()))
}

async fn decode_source_url(url: &str, resolution: u32) -> Result<(u32, u32, Vec<u8>), String> {
    let image = web_sys::HtmlImageElement::new()
        .map_err(|_| "The source image could not be opened.".to_string())?;
    web_sys::HtmlImageElement::set_src(&image, url);
    JsFuture::from(web_sys::HtmlImageElement::decode(&image))
        .await
        .map_err(|_| "The source image could not be decoded.".to_string())?;
    let source_width = web_sys::HtmlImageElement::natural_width(&image).max(1);
    let source_height = web_sys::HtmlImageElement::natural_height(&image).max(1);
    let scale = (resolution as f64 / source_width.max(source_height) as f64).min(1.0);
    let width = ((source_width as f64 * scale).round() as u32).max(1);
    let height = ((source_height as f64 * scale).round() as u32).max(1);

    let canvas = web_sys::Document::create_element(&document(), "canvas")
        .map_err(|_| "A canvas could not be created.".to_string())?
        .dyn_into::<web_sys::HtmlCanvasElement>()
        .map_err(|_| "A canvas could not be created.".to_string())?;
    web_sys::HtmlCanvasElement::set_width(&canvas, width);
    web_sys::HtmlCanvasElement::set_height(&canvas, height);
    let context = web_sys::HtmlCanvasElement::get_context(&canvas, "2d")
        .map_err(|_| "A canvas context could not be created.".to_string())?
        .ok_or_else(|| "A canvas context could not be created.".to_string())?
        .dyn_into::<web_sys::CanvasRenderingContext2d>()
        .map_err(|_| "A canvas context could not be created.".to_string())?;
    web_sys::CanvasRenderingContext2d::draw_image_with_html_image_element_and_dw_and_dh(
        &context,
        &image,
        0.0,
        0.0,
        width as f64,
        height as f64,
    )
    .map_err(|_| "The image could not be drawn.".to_string())?;
    let image_data = web_sys::CanvasRenderingContext2d::get_image_data(
        &context,
        0.0,
        0.0,
        width as f64,
        height as f64,
    )
    .map_err(|_| "The image pixels could not be read.".to_string())?;
    Ok((
        width,
        height,
        web_sys::ImageData::data(&image_data).to_vec(),
    ))
}

/// Calls the on-demand JPEG XL wasm module installed by index.html.
async fn decode_jxl_via_js(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    let function = js_sys::Reflect::get(&window(), &JsValue::from_str("decodeJxl"))
        .ok()
        .and_then(|value| value.dyn_into::<js_sys::Function>().ok())
        .ok_or_else(|| "The JPEG XL decoder is unavailable.".to_string())?;
    let promise = function
        .call1(&JsValue::UNDEFINED, &js_sys::Uint8Array::from(bytes))
        .map_err(|_| "The JPEG XL image could not be decoded.".to_string())?
        .dyn_into::<js_sys::Promise>()
        .map_err(|_| "The JPEG XL image could not be decoded.".to_string())?;
    let value = JsFuture::from(promise).await.map_err(|error| {
        error
            .as_string()
            .unwrap_or_else(|| "The JPEG XL image could not be decoded.".to_string())
    })?;
    let field = |key: &str| js_sys::Reflect::get(&value, &JsValue::from_str(key)).ok();
    let width = field("width")
        .and_then(|value| value.as_f64())
        .unwrap_or(0.0) as u32;
    let height = field("height")
        .and_then(|value| value.as_f64())
        .unwrap_or(0.0) as u32;
    let data = field("data")
        .map(|value| js_sys::Uint8Array::new(&value).to_vec())
        .unwrap_or_default();
    if width == 0 || height == 0 || data.is_empty() {
        return Err("The JPEG XL image could not be decoded.".to_string());
    }
    Ok((width, height, data))
}

fn normalize_source_pixels(
    width: u32,
    height: u32,
    data: Vec<u8>,
    resolution: u32,
) -> Result<(u32, u32, Vec<u8>), String> {
    let mut image =
        RgbaImage::new(width as usize, height as usize, data).map_err(|error| error.to_string())?;
    img2svg_core::preprocess::resize_to_resolution(&mut image, resolution);
    Ok((image.width as u32, image.height as u32, image.data))
}

async fn read_blob(blob: &web_sys::Blob) -> Result<Vec<u8>, String> {
    let buffer = JsFuture::from(web_sys::Blob::array_buffer(blob))
        .await
        .map_err(|_| "The source image could not be read.".to_string())?;
    Ok(js_sys::Uint8Array::new(&buffer).to_vec())
}

async fn clipboard_image() -> Result<(web_sys::Blob, String), String> {
    let clipboard = web_sys::Navigator::clipboard(&window().navigator());
    let value = JsFuture::from(web_sys::Clipboard::read(&clipboard))
        .await
        .map_err(|_| "Clipboard access was denied or is unavailable.".to_string())?;
    let items = js_sys::Array::from(&value);
    for item in items.iter() {
        let Ok(item) = item.dyn_into::<web_sys::ClipboardItem>() else {
            continue;
        };
        let types = web_sys::ClipboardItem::types(&item);
        for index in 0..types.length() {
            let mime = types.get(index).as_string().unwrap_or_default();
            if !mime.starts_with("image/") {
                continue;
            }
            let value = JsFuture::from(web_sys::ClipboardItem::get_type(&item, &mime))
                .await
                .map_err(|_| "The clipboard image could not be read.".to_string())?;
            if let Ok(blob) = value.dyn_into::<web_sys::Blob>() {
                return Ok((blob, mime));
            }
        }
    }
    Err("The clipboard does not contain an image.".to_string())
}

async fn png_for_clipboard(blob: &web_sys::Blob) -> Result<web_sys::Blob, String> {
    let url = web_sys::Url::create_object_url_with_blob(blob)
        .map_err(|_| "The source image could not be opened.".to_string())?;
    let result = async {
        let image = web_sys::HtmlImageElement::new()
            .map_err(|_| "The source image could not be opened.".to_string())?;
        web_sys::HtmlImageElement::set_src(&image, &url);
        JsFuture::from(web_sys::HtmlImageElement::decode(&image))
            .await
            .map_err(|_| "The source image could not be decoded.".to_string())?;
        let source_width = web_sys::HtmlImageElement::natural_width(&image).max(1);
        let source_height = web_sys::HtmlImageElement::natural_height(&image).max(1);
        let scale = (700.0 / source_width.max(source_height) as f64).min(1.0);
        let width = ((source_width as f64 * scale).round() as u32).max(1);
        let height = ((source_height as f64 * scale).round() as u32).max(1);
        let canvas = web_sys::Document::create_element(&document(), "canvas")
            .map_err(|_| "A canvas could not be created.".to_string())?
            .dyn_into::<web_sys::HtmlCanvasElement>()
            .map_err(|_| "A canvas could not be created.".to_string())?;
        web_sys::HtmlCanvasElement::set_width(&canvas, width);
        web_sys::HtmlCanvasElement::set_height(&canvas, height);
        let context = web_sys::HtmlCanvasElement::get_context(&canvas, "2d")
            .map_err(|_| "A canvas context could not be created.".to_string())?
            .ok_or_else(|| "A canvas context could not be created.".to_string())?
            .dyn_into::<web_sys::CanvasRenderingContext2d>()
            .map_err(|_| "A canvas context could not be created.".to_string())?;
        web_sys::CanvasRenderingContext2d::draw_image_with_html_image_element_and_dw_and_dh(
            &context,
            &image,
            0.0,
            0.0,
            width as f64,
            height as f64,
        )
        .map_err(|_| "The source image could not be drawn.".to_string())?;
        let data_url = web_sys::HtmlCanvasElement::to_data_url_with_type(&canvas, "image/png")
            .map_err(|_| "The source image could not be converted to PNG.".to_string())?;
        let encoded = data_url
            .split_once(',')
            .map(|(_, data)| data)
            .ok_or_else(|| "The source image could not be converted to PNG.".to_string())?;
        let decoded = web_sys::Window::atob(&window(), encoded)
            .map_err(|_| "The source image could not be converted to PNG.".to_string())?;
        let bytes: Vec<u8> = decoded.chars().map(|byte| byte as u8).collect();
        blob_from_bytes(&bytes, "image/png")
            .map_err(|_| "The source image could not be converted to PNG.".to_string())
    }
    .await;
    let _ = web_sys::Url::revoke_object_url(&url);
    result
}

fn start_source_clipboard_write(blob: web_sys::Blob) -> Result<js_sys::Promise, String> {
    let source = blob.clone();
    let png = js_sys::Promise::new(&mut |resolve, reject| {
        let blob = source.clone();
        spawn_local(async move {
            match png_for_clipboard(&blob).await {
                Ok(blob) => {
                    let _ = resolve.call1(&JsValue::UNDEFINED, blob.as_ref());
                }
                Err(message) => {
                    let _ = reject.call1(&JsValue::UNDEFINED, &JsValue::from_str(&message));
                }
            }
        });
    });
    let values = js_sys::Object::new();
    js_sys::Reflect::set(&values, &JsValue::from_str("image/png"), &png)
        .map_err(|_| "Clipboard image data could not be prepared.".to_string())?;
    let item = web_sys::ClipboardItem::new_with_record_from_str_to_blob_promise(&values)
        .map_err(|_| "Image copying is not supported by this browser.".to_string())?;
    let items = js_sys::Array::new();
    items.push(item.as_ref());
    let clipboard = web_sys::Navigator::clipboard(&window().navigator());
    Ok(web_sys::Clipboard::write(&clipboard, items.as_ref()))
}

/// Decode in Rust when possible (PNG, JPEG, GIF, WebP, TIFF, SVG, JPEG XL),
/// falling back to the browser's image decoder for everything else (AVIF...).
async fn decode_source(
    blob: &web_sys::Blob,
    resolution: u32,
) -> Result<(u32, u32, Vec<u8>), String> {
    let bytes = read_blob(blob).await?;
    if img2svg_core::codecs::looks_like_jxl(&bytes) {
        let (width, height, data) = decode_jxl_via_js(&bytes).await?;
        return normalize_source_pixels(width, height, data, resolution);
    }
    // The browser applies EXIF orientation and ICC color conversion like
    // Sharp does; the Rust decoder is the fallback for formats it cannot show.
    match decode_with_browser(blob, resolution).await {
        Ok((width, height, data)) => normalize_source_pixels(width, height, data, resolution),
        Err(browser_error) => match img2svg_core::decode(&bytes) {
            Ok(image) => normalize_source_pixels(
                image.width as u32,
                image.height as u32,
                image.data,
                resolution,
            ),
            Err(_) => Err(browser_error),
        },
    }
}

fn color_layer_limit(image: &RgbaImage) -> u16 {
    img2svg_core::auto::profile(image)
        .distinct_color_buckets
        .clamp(2, 256) as u16
}

fn format_file_size(bytes: usize) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KiB", bytes as f64 / 1024.0)
    } else {
        format!("{:.2} MiB", bytes as f64 / (1024.0 * 1024.0))
    }
}

async fn decode_with_browser(
    blob: &web_sys::Blob,
    resolution: u32,
) -> Result<(u32, u32, Vec<u8>), String> {
    let url = web_sys::Url::create_object_url_with_blob(blob)
        .map_err(|_| "The source image could not be opened.".to_string())?;
    let result = decode_source_url(&url, resolution).await;
    let _ = web_sys::Url::revoke_object_url(&url);
    result
}

async fn trace_blob(
    blob: web_sys::Blob,
    settings: Settings,
) -> Result<img2svg_core::Traced, String> {
    let (width, height, data) = decode_source(&blob, settings.resolution).await?;
    let settings_json = serde_json::to_string(&settings).map_err(|error| error.to_string())?;
    let value = match trace_in_worker(width, height, &data, &settings_json) {
        Ok(promise) => JsFuture::from(promise).await.map_err(|error| {
            error
                .as_string()
                .unwrap_or_else(|| "Tracing failed.".to_string())
        })?,
        Err(_) => {
            // Keep the fallback on the same Potrace/VTracer and cleanup path as
            // the worker. Calling core::vectorize here silently ignored the
            // selected tracer and skipped the web-only output normalization.
            let svg = trace_image(width, height, &data, &settings_json)
                .await
                .map_err(|error| {
                    error
                        .as_string()
                        .unwrap_or_else(|| "Tracing failed.".to_string())
                })?;
            JsValue::from_str(&svg)
        }
    };
    let svg = value
        .as_string()
        .ok_or_else(|| "Tracing failed.".to_string())?;
    Ok(img2svg_core::Traced {
        svg,
        width,
        height,
        path_count: 0,
    })
}

struct TraceWorker {
    worker: web_sys::Worker,
    jobs: Rc<RefCell<HashMap<u32, (js_sys::Function, js_sys::Function)>>>,
    next_id: u32,
    _handler: Closure<dyn FnMut(web_sys::MessageEvent)>,
    _error_handler: Closure<dyn FnMut(web_sys::Event)>,
    _message_error_handler: Closure<dyn FnMut(web_sys::MessageEvent)>,
}

thread_local! {
    static TRACE_WORKER: RefCell<Option<TraceWorker>> = const { RefCell::new(None) };
}

/// Send a trace to the module worker. It runs the same wasm instance, so the
/// UI thread stays responsive without downloading a second bundle.
fn trace_in_worker(
    width: u32,
    height: u32,
    data: &[u8],
    settings_json: &str,
) -> Result<js_sys::Promise, String> {
    TRACE_WORKER.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.is_none() {
            let url = js_sys::Reflect::get(&window(), &JsValue::from_str("__traceWorkerUrl"))
                .ok()
                .and_then(|value| value.as_string())
                .ok_or_else(|| "The tracing worker is unavailable.".to_string())?;
            let options = web_sys::WorkerOptions::new();
            web_sys::WorkerOptions::set_type(&options, web_sys::WorkerType::Module);
            let worker = web_sys::Worker::new_with_options(&url, &options)
                .map_err(|_| "The tracing worker could not be started.".to_string())?;
            let jobs: Rc<RefCell<HashMap<u32, (js_sys::Function, js_sys::Function)>>> =
                Rc::new(RefCell::new(HashMap::new()));
            let handler_jobs = jobs.clone();
            let handler = Closure::<dyn FnMut(web_sys::MessageEvent)>::new(
                move |event: web_sys::MessageEvent| {
                    let message = web_sys::MessageEvent::data(&event);
                    let field =
                        |key: &str| js_sys::Reflect::get(&message, &JsValue::from_str(key)).ok();
                    let id = field("id").and_then(|value| value.as_f64()).unwrap_or(0.0) as u32;
                    let Some((resolve, reject)) = handler_jobs.borrow_mut().remove(&id) else {
                        return;
                    };
                    if field("type").and_then(|value| value.as_string()).as_deref() == Some("done")
                    {
                        let svg = field("svg")
                            .and_then(|value| value.as_string())
                            .unwrap_or_default();
                        let _ = resolve.call1(&JsValue::UNDEFINED, &JsValue::from_str(&svg));
                    } else {
                        let text = field("message")
                            .and_then(|value| value.as_string())
                            .unwrap_or_else(|| "Tracing failed in the worker.".to_string());
                        let _ = reject.call1(&JsValue::UNDEFINED, &JsValue::from_str(&text));
                    }
                },
            );
            web_sys::EventTarget::add_event_listener_with_callback(
                worker.unchecked_ref(),
                "message",
                handler.as_ref().unchecked_ref(),
            )
            .map_err(|_| "The tracing worker could not be started.".to_string())?;
            let error_jobs = jobs.clone();
            let error_handler = Closure::<dyn FnMut(web_sys::Event)>::new(move |_event| {
                let pending: Vec<_> = error_jobs.borrow_mut().drain().collect();
                for (_, (_, reject)) in pending {
                    let _ = reject.call1(
                        &JsValue::UNDEFINED,
                        &JsValue::from_str("The tracing worker crashed or failed to load."),
                    );
                }
            });
            web_sys::EventTarget::add_event_listener_with_callback(
                worker.unchecked_ref(),
                "error",
                error_handler.as_ref().unchecked_ref(),
            )
            .map_err(|_| "The tracing worker could not be started.".to_string())?;
            let msg_error_jobs = jobs.clone();
            let message_error_handler =
                Closure::<dyn FnMut(web_sys::MessageEvent)>::new(move |_event| {
                    let pending: Vec<_> = msg_error_jobs.borrow_mut().drain().collect();
                    for (_, (_, reject)) in pending {
                        let _ = reject.call1(
                            &JsValue::UNDEFINED,
                            &JsValue::from_str(
                                "The tracing worker returned an unreadable message.",
                            ),
                        );
                    }
                });
            web_sys::EventTarget::add_event_listener_with_callback(
                worker.unchecked_ref(),
                "messageerror",
                message_error_handler.as_ref().unchecked_ref(),
            )
            .map_err(|_| "The tracing worker could not be started.".to_string())?;
            *slot = Some(TraceWorker {
                worker,
                jobs,
                next_id: 0,
                _handler: handler,
                _error_handler: error_handler,
                _message_error_handler: message_error_handler,
            });
        }
        let trace = slot.as_mut().expect("worker was just created");
        trace.next_id += 1;
        let id = trace.next_id;
        let jobs = trace.jobs.clone();
        let worker = trace.worker.clone();
        let promise = js_sys::Promise::new(&mut |resolve, reject| {
            jobs.borrow_mut().insert(id, (resolve, reject));
            let message = js_sys::Object::new();
            let put = |key: &str, value: &JsValue| {
                let _ = js_sys::Reflect::set(&message, &JsValue::from_str(key), value);
            };
            put("id", &JsValue::from_f64(id as f64));
            put("width", &JsValue::from_f64(width as f64));
            put("height", &JsValue::from_f64(height as f64));
            let array = js_sys::Uint8Array::from(data);
            let buffer = array.buffer();
            put("buffer", &buffer);
            put(
                "settings",
                &js_sys::JSON::parse(settings_json).unwrap_or(JsValue::NULL),
            );
            let transfer = js_sys::Array::new();
            transfer.push(&buffer);
            let _ = web_sys::Worker::post_message_with_transfer(&worker, &message, &transfer);
        });
        Ok(promise)
    })
}

const HISTORY_KEY: &str = "img2svg-history";
const HISTORY_LIMIT_KEY: &str = "img2svg-history-limit";
const CONFIG_KEY: &str = "img2svg-config";
const PRESETS_KEY: &str = "img2svg-presets";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct SavedPreset {
    name: String,
    settings: Settings,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct AppConfig {
    #[serde(default = "d_config_version")]
    version: u32,
    #[serde(default)]
    settings: Settings,
    #[serde(default)]
    post_smooth: u8,
    #[serde(default)]
    post_simplify: u8,
    #[serde(default)]
    minify_export: bool,
    #[serde(default = "d_export_scale")]
    export_scale: u32,
    #[serde(default = "d_theme")]
    theme: String,
    #[serde(default = "d_history_limit")]
    history_limit: usize,
    #[serde(default = "d_preview_bg")]
    preview_bg: String,
    #[serde(default = "d_neutral_pct")]
    brightness: i32,
    #[serde(default = "d_neutral_pct")]
    contrast: i32,
    #[serde(default = "d_neutral_pct")]
    saturation: i32,
    #[serde(default)]
    hue: i32,
    #[serde(default)]
    saved_presets: Vec<SavedPreset>,
}

fn d_config_version() -> u32 {
    4
}
fn d_export_scale() -> u32 {
    1
}
fn d_theme() -> String {
    "system".to_string()
}
fn d_history_limit() -> usize {
    50
}
fn d_preview_bg() -> String {
    "checker".to_string()
}
fn d_neutral_pct() -> i32 {
    100
}

fn read_app_config() -> Option<AppConfig> {
    local_storage()
        .and_then(|storage| {
            web_sys::Storage::get_item(&storage, CONFIG_KEY)
                .ok()
                .flatten()
        })
        .and_then(|text| serde_json::from_str::<AppConfig>(&text).ok())
}

fn save_app_config(config: &AppConfig) {
    if let Some(storage) = local_storage() {
        if let Ok(text) = serde_json::to_string(config) {
            let _ = web_sys::Storage::set_item(&storage, CONFIG_KEY, &text);
        }
    }
}

fn read_saved_presets() -> Vec<SavedPreset> {
    local_storage()
        .and_then(|storage| {
            web_sys::Storage::get_item(&storage, PRESETS_KEY)
                .ok()
                .flatten()
        })
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn save_saved_presets(presets: &[SavedPreset]) {
    if let Some(storage) = local_storage() {
        if let Ok(text) = serde_json::to_string(presets) {
            let _ = web_sys::Storage::set_item(&storage, PRESETS_KEY, &text);
        }
    }
}

fn parse_imported_config(json: &str) -> Result<AppConfig, String> {
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(json) {
        if value.get("settings").is_some() {
            if let Ok(config) = serde_json::from_value::<AppConfig>(value.clone()) {
                return Ok(config);
            }
        }
        if let Ok(settings) = serde_json::from_value::<Settings>(value) {
            return Ok(AppConfig {
                version: d_config_version(),
                settings: settings.clamped(),
                post_smooth: 0,
                post_simplify: 0,
                minify_export: false,
                export_scale: 1,
                theme: "system".to_string(),
                history_limit: read_history_limit(),
                preview_bg: "checker".to_string(),
                brightness: 100,
                contrast: 100,
                saturation: 100,
                hue: 0,
                saved_presets: read_saved_presets(),
            });
        }
    }
    Err("Invalid config JSON. Expected an img2svg config or settings object.".to_string())
}

fn read_history_limit() -> usize {
    local_storage()
        .and_then(|storage| {
            web_sys::Storage::get_item(&storage, HISTORY_LIMIT_KEY)
                .ok()
                .flatten()
        })
        .and_then(|text| text.parse::<usize>().ok())
        .map(|n| n.clamp(1, 50))
        .unwrap_or(50)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct HistoryItem {
    name: String,
    created: f64,
    svg: String,
}

type PanGesture = (i32, f64, f64, f64, f64);

fn local_storage() -> Option<web_sys::Storage> {
    web_sys::Window::local_storage(&window()).ok().flatten()
}

fn read_history() -> Vec<HistoryItem> {
    local_storage()
        .and_then(|storage| {
            web_sys::Storage::get_item(&storage, HISTORY_KEY)
                .ok()
                .flatten()
        })
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

#[derive(Clone, Debug, Deserialize)]
struct SampleEntry {
    id: String,
    file: String,
    name: String,
    category: String,
    description: String,
    #[serde(default)]
    settings: Settings,
}

#[derive(Clone, Debug, Deserialize)]
struct ReleaseVersion {
    tag: String,
    url: String,
}

#[derive(Deserialize)]
struct ReleaseManifest {
    releases: Vec<ReleaseVersion>,
}

#[component]
fn App() -> impl IntoView {
    let release_versions = RwSignal::new(Vec::<ReleaseVersion>::new());
    let versions_signal = release_versions;
    spawn_local(async move {
        let current_tag = format!("v{}", env!("CARGO_PKG_VERSION"));
        let mut loaded: Option<Vec<ReleaseVersion>> = None;
        if let Ok(response) = JsFuture::from(window().fetch_with_str("./versions.json")).await {
            if let Ok(response) = response.dyn_into::<web_sys::Response>() {
                if response.ok() {
                    if let Ok(body) = response.text() {
                        if let Ok(text) = JsFuture::from(body).await {
                            if let Some(text) = text.as_string() {
                                if let Ok(manifest) = serde_json::from_str::<ReleaseManifest>(&text)
                                {
                                    loaded = Some(manifest.releases);
                                }
                            }
                        }
                    }
                }
            }
        }
        let releases = loaded.unwrap_or_else(|| {
            [
                "v0.9.0", "v0.8.2", "v0.8.1", "v0.8.0", "v0.7.0", "v0.6.0", "v0.5.1", "v0.5.0",
                "v0.4.0", "v0.3.0", "v0.2.0", "v0.1.0",
            ]
            .into_iter()
            .map(|tag| ReleaseVersion {
                tag: tag.to_string(),
                url: format!("https://aliasfoxkde.github.io/img2svg/releases/{tag}/"),
            })
            .collect()
        });
        versions_signal.set(
            releases
                .into_iter()
                .filter(|release| release.tag != current_tag)
                .collect(),
        );
    });
    let saved_cfg = read_app_config().map(|mut config| {
        if config.version < 4 {
            config.settings.simplify = 10;
            config.settings.min_area = 5;
            config.version = 4;
            save_app_config(&config);
        }
        config
    });
    let initial_settings = saved_cfg
        .as_ref()
        .map(|c| c.settings.clamped())
        .unwrap_or_default();

    let colors = RwSignal::new(initial_settings.quantize_k);
    let resolution = RwSignal::new(initial_settings.resolution.min(MAX_TRACE_RESOLUTION));
    let smooth = RwSignal::new(initial_settings.smoothing);
    let simplify = RwSignal::new(initial_settings.simplify);
    let cleanup = RwSignal::new(initial_settings.cleanup);
    let connect_lines = RwSignal::new(initial_settings.connect_lines);
    let line_thickness = RwSignal::new(initial_settings.line_thickness);
    let min_area = RwSignal::new(initial_settings.min_area);
    let precision = RwSignal::new(initial_settings.precision);
    let post_smooth = RwSignal::new(saved_cfg.as_ref().map(|c| c.post_smooth).unwrap_or(0));
    let post_simplify = RwSignal::new(saved_cfg.as_ref().map(|c| c.post_simplify).unwrap_or(0));
    let minify_export = RwSignal::new(saved_cfg.as_ref().map(|c| c.minify_export).unwrap_or(false));
    let pre_contrast = RwSignal::new(initial_settings.pre_contrast);
    let pre_brightness = RwSignal::new(initial_settings.pre_brightness);
    let pre_threshold = RwSignal::new(initial_settings.pre_threshold);
    let invert = RwSignal::new(initial_settings.invert);
    let seam_overlap = RwSignal::new(initial_settings.seam_overlap);
    let alphamax = RwSignal::new(initial_settings.alphamax);
    let turnpolicy = RwSignal::new(initial_settings.turnpolicy);
    let quantizer = RwSignal::new(quantizer_name(initial_settings.quantizer).to_string());
    let palette_mode = RwSignal::new(palette_mode_name(initial_settings.palette_mode).to_string());
    let max_color_layers = RwSignal::new(256u16);
    let remove_background = RwSignal::new(initial_settings.remove_background);
    let recover_checkerboard = RwSignal::new(initial_settings.recover_checkerboard);
    let monochrome = RwSignal::new(initial_settings.monochrome);
    let gradient_mode = RwSignal::new(
        match initial_settings.gradient_mode {
            img2svg_core::settings::GradientMode::Auto => "auto",
            img2svg_core::settings::GradientMode::Off => "off",
            img2svg_core::settings::GradientMode::Linear => "linear",
            img2svg_core::settings::GradientMode::Radial => "radial",
            img2svg_core::settings::GradientMode::Mesh => "mesh",
            img2svg_core::settings::GradientMode::Averaged => "averaged",
        }
        .to_string(),
    );
    let gradient_stops = RwSignal::new(initial_settings.gradient_stops);
    let gradient_angle = RwSignal::new(initial_settings.gradient_angle);
    let gradient_softness = RwSignal::new(initial_settings.gradient_softness);
    let gradient_complexity = RwSignal::new(initial_settings.gradient_complexity);
    let region_gradients = RwSignal::new(initial_settings.region_gradients);
    let tracer = RwSignal::new(
        match initial_settings.tracer {
            img2svg_core::settings::Tracer::Potrace => "potrace",
            img2svg_core::settings::Tracer::Vtracer => "vtracer",
            img2svg_core::settings::Tracer::LayeredColor => "layered_color",
        }
        .to_string(),
    );
    let saved_presets: RwSignal<Vec<SavedPreset>> = RwSignal::new(read_saved_presets());
    let new_preset_name = RwSignal::new(String::new());

    let selected_file: RwSignal<Option<web_sys::Blob>> = RwSignal::new(None);
    let original_url: RwSignal<Option<String>> = RwSignal::new(None);
    let source_name = RwSignal::new(String::new());
    let status: RwSignal<(String, bool)> = RwSignal::new((String::new(), false));
    let qr_svg: RwSignal<Option<String>> = RwSignal::new(None);
    let qr_url: RwSignal<Option<String>> = RwSignal::new(None);
    let share_open = RwSignal::new(false);
    let outside_share_listener = leptos::leptos_dom::helpers::window_event_listener(
        leptos::ev::pointerdown,
        move |event: web_sys::PointerEvent| {
            close_share_if_outside(event.target(), share_open, qr_svg);
        },
    );
    on_cleanup(move || outside_share_listener.remove());
    let vector_polish_enabled = RwSignal::new(false);
    let tracing = RwSignal::new(false);
    let svg_text: RwSignal<Option<String>> = RwSignal::new(None);
    let simple_gradient_available = Memo::new(move |_| {
        svg_text
            .get()
            .is_some_and(|svg| img2svg_core::export::simple_gradient(&svg).is_some())
    });
    let preview_url: RwSignal<Option<String>> = RwSignal::new(None);
    let preview_modal_open = RwSignal::new(false);
    let editor_open = RwSignal::new(false);
    let dragging_compare = RwSignal::new(false);
    let preview_modal_bg = RwSignal::new(
        saved_cfg
            .as_ref()
            .map(|c| c.preview_bg.clone())
            .filter(|v| matches!(v.as_str(), "checker" | "light" | "dark"))
            .unwrap_or_else(|| "checker".to_string()),
    );
    let downloads_visible = RwSignal::new(false);
    let over = RwSignal::new(false);
    let source_menu_open = RwSignal::new(false);
    let source_menu_position = RwSignal::new((0.0f64, 0.0f64));
    let sample_loading = RwSignal::new(false);
    let previous_sample_id: RwSignal<Option<String>> = RwSignal::new(None);
    let selected_sample_id = RwSignal::new(String::new());
    let sample_manifest: RwSignal<Vec<SampleEntry>> = RwSignal::new(Vec::new());
    let sample_catalog = sample_manifest;
    spawn_local(async move {
        if let Ok(text) = fetch_text("./samples/manifest.json").await {
            if let Ok(manifest) = serde_json::from_str::<Vec<SampleEntry>>(&text) {
                sample_catalog.set(manifest);
            }
        }
    });
    let preset = RwSignal::new("balanced".to_string());
    let compare_value = RwSignal::new(50u32);
    let zoom = RwSignal::new("1".to_string());
    let pan_mode = RwSignal::new(false);
    let pan_offset = RwSignal::new((0.0_f64, 0.0_f64));
    let pan_start: RwSignal<Option<PanGesture>> = RwSignal::new(None);
    let export_scale = RwSignal::new(
        saved_cfg
            .as_ref()
            .map(|c| c.export_scale)
            .filter(|v| matches!(v, 1 | 2 | 4 | 8))
            .unwrap_or(1),
    );
    let history: RwSignal<Vec<HistoryItem>> = RwSignal::new(read_history());
    let history_limit = RwSignal::new(
        saved_cfg
            .as_ref()
            .map(|c| c.history_limit.clamp(1, 50))
            .unwrap_or_else(read_history_limit),
    );
    let history_open = RwSignal::new(false);
    let history_swipe_start: RwSignal<Option<(f64, f64)>> = RwSignal::new(None);
    let pan_move_listener = leptos::leptos_dom::helpers::window_event_listener(
        leptos::ev::pointermove,
        move |event: web_sys::PointerEvent| {
            if let Some((pointer_id, start_x, start_y, origin_x, origin_y)) =
                pan_start.get_untracked()
            {
                if pointer_id == event.pointer_id() {
                    pan_offset.set((
                        origin_x + event.client_x() as f64 - start_x,
                        origin_y + event.client_y() as f64 - start_y,
                    ));
                }
            }
        },
    );
    let pan_end_listener = leptos::leptos_dom::helpers::window_event_listener(
        leptos::ev::pointerup,
        move |event: web_sys::PointerEvent| {
            if pan_start
                .get_untracked()
                .is_some_and(|(pointer_id, _, _, _, _)| pointer_id == event.pointer_id())
            {
                pan_start.set(None);
            }
        },
    );
    let pan_cancel_listener = leptos::leptos_dom::helpers::window_event_listener(
        leptos::ev::pointercancel,
        move |event: web_sys::PointerEvent| {
            if pan_start
                .get_untracked()
                .is_some_and(|(pointer_id, _, _, _, _)| pointer_id == event.pointer_id())
            {
                pan_start.set(None);
            }
        },
    );
    let history_swipe_down_listener = leptos::leptos_dom::helpers::window_event_listener(
        leptos::ev::pointerdown,
        move |event: web_sys::PointerEvent| {
            if pan_start.get_untracked().is_some()
                || editor_open.get_untracked()
                || preview_modal_open.get_untracked()
            {
                history_swipe_start.set(None);
                return;
            }
            if event.pointer_type() != "touch" {
                history_swipe_start.set(None);
                return;
            }
            let ignored_target = web_sys::Event::target(&event)
                .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
                .is_some_and(|el| {
                    el.closest("input, select, textarea, .compare, .preset-row, .layer-grid")
                        .ok()
                        .flatten()
                        .is_some()
                });
            if ignored_target {
                history_swipe_start.set(None);
                return;
            }
            let width = web_sys::Window::inner_width(&window())
                .ok()
                .and_then(|value| value.as_f64())
                .unwrap_or(0.0);
            let x = event.client_x() as f64;
            let open = history_open.get_untracked();
            if width > 0.0 && width <= 720.0 && (open || x >= width * 0.5) {
                history_swipe_start.set(Some((x, event.client_y() as f64)));
            } else {
                history_swipe_start.set(None);
            }
        },
    );
    let history_swipe_move_listener = leptos::leptos_dom::helpers::window_event_listener(
        leptos::ev::pointermove,
        move |event: web_sys::PointerEvent| {
            if event.pointer_type() != "touch" {
                return;
            }
            if let Some((start_x, start_y)) = history_swipe_start.get_untracked() {
                let dx = start_x - event.client_x() as f64;
                let dy = (start_y - event.client_y() as f64).abs();
                if dy > 72.0 && dy > dx.abs() {
                    history_swipe_start.set(None);
                    return;
                }
                if !history_open.get_untracked() && dx >= 56.0 && dx > dy * 1.5 {
                    history_swipe_start.set(None);
                    history_open.set(true);
                } else if history_open.get_untracked() && -dx >= 56.0 && -dx > dy * 1.5 {
                    history_swipe_start.set(None);
                    history_open.set(false);
                }
            }
        },
    );
    let history_swipe_up_listener = leptos::leptos_dom::helpers::window_event_listener(
        leptos::ev::pointerup,
        move |event: web_sys::PointerEvent| {
            let start = history_swipe_start.get_untracked();
            history_swipe_start.set(None);
            if let Some((start_x, start_y)) = start {
                let dx = start_x - event.client_x() as f64;
                let dy = (start_y - event.client_y() as f64).abs();
                if !history_open.get_untracked() && dx >= 56.0 && dx > dy * 1.5 {
                    history_open.set(true);
                } else if history_open.get_untracked() && -dx >= 56.0 && -dx > dy * 1.5 {
                    history_open.set(false);
                }
            }
        },
    );
    let history_swipe_cancel_listener =
        leptos::leptos_dom::helpers::window_event_listener(leptos::ev::pointercancel, move |_| {
            history_swipe_start.set(None)
        });
    on_cleanup(move || {
        pan_move_listener.remove();
        pan_end_listener.remove();
        pan_cancel_listener.remove();
        history_swipe_down_listener.remove();
        history_swipe_move_listener.remove();
        history_swipe_up_listener.remove();
        history_swipe_cancel_listener.remove();
    });
    let mobile_panel = RwSignal::new("source".to_string());
    let theme = RwSignal::new(
        saved_cfg
            .as_ref()
            .map(|c| c.theme.clone())
            .filter(|value| matches!(value.as_str(), "system" | "light" | "dark"))
            .or_else(|| {
                local_storage().and_then(|storage| {
                    web_sys::Storage::get_item(&storage, "img2svg-theme")
                        .ok()
                        .flatten()
                })
            })
            .filter(|value| matches!(value.as_str(), "system" | "light" | "dark"))
            .unwrap_or_else(|| "system".to_string()),
    );
    let selection_version = RwSignal::new(0u32);
    let base_svg: RwSignal<Option<String>> = RwSignal::new(None);
    let original_svg: RwSignal<Option<String>> = RwSignal::new(None);
    let layer_undo_stack: RwSignal<Vec<(String, Vec<LayerEdit>)>> = RwSignal::new(Vec::new());
    let layers: RwSignal<Vec<LayerEdit>> = RwSignal::new(Vec::new());
    let brightness = RwSignal::new(saved_cfg.as_ref().map(|c| c.brightness).unwrap_or(100));
    let contrast = RwSignal::new(saved_cfg.as_ref().map(|c| c.contrast).unwrap_or(100));
    let saturation = RwSignal::new(saved_cfg.as_ref().map(|c| c.saturation).unwrap_or(100));
    let hue = RwSignal::new(saved_cfg.as_ref().map(|c| c.hue).unwrap_or(0));

    let compare_ref = NodeRef::<html::Div>::new();
    let preview_shell_ref = NodeRef::<html::Div>::new();
    let before_clip_ref = NodeRef::<html::Div>::new();
    let compare_line_ref = NodeRef::<html::Div>::new();
    let lens_ref = NodeRef::<html::Div>::new();
    let lens_img_ref = NodeRef::<html::Img>::new();
    let before_image_ref = NodeRef::<html::Img>::new();
    let after_image_ref = NodeRef::<html::Img>::new();

    let update_compare = move |value: f64| {
        if let Some(element) = before_clip_ref.get() {
            let style =
                web_sys::HtmlElement::style(element.unchecked_ref::<web_sys::HtmlElement>());
            let _ =
                web_sys::CssStyleDeclaration::set_property(&style, "--clip", &format!("{value}%"));
        }
        if let Some(element) = compare_line_ref.get() {
            let style =
                web_sys::HtmlElement::style(element.unchecked_ref::<web_sys::HtmlElement>());
            let _ =
                web_sys::CssStyleDeclaration::set_property(&style, "left", &format!("{value}%"));
        }
        if let Some(element) = compare_ref.get() {
            let style =
                web_sys::HtmlElement::style(element.unchecked_ref::<web_sys::HtmlElement>());
            let fraction = (value / 100.0).max(0.001);
            let _ =
                web_sys::CssStyleDeclaration::set_property(&style, "--clip", &fraction.to_string());
            let _ = web_sys::CssStyleDeclaration::set_property(
                &style,
                "--clip-inverse",
                &(1.0 / fraction).to_string(),
            );
        }
    };

    let apply_theme = move || {
        let dark = match theme.get_untracked().as_str() {
            "dark" => true,
            "light" => false,
            _ => system_prefers_dark(),
        };
        if let Some(root) = web_sys::Window::document(&window())
            .and_then(|document| web_sys::Document::document_element(&document))
        {
            let _ = web_sys::Element::class_list(&root).toggle_with_force("dark", dark);
        }
    };

    let cycle_theme = move || {
        let next = match theme.get_untracked().as_str() {
            "system" => "light",
            "light" => "dark",
            _ => "system",
        };
        theme.set(next.to_string());
        if let Some(storage) = local_storage() {
            let _ = web_sys::Storage::set_item(&storage, "img2svg-theme", next);
        }
        apply_theme();
    };
    apply_theme();

    let apply_settings = move |settings: Settings| {
        colors.set(settings.quantize_k.min(max_color_layers.get_untracked()));
        resolution.set(settings.resolution.min(MAX_TRACE_RESOLUTION));
        smooth.set(settings.smoothing);
        simplify.set(settings.simplify);
        cleanup.set(settings.cleanup);
        connect_lines.set(settings.connect_lines);
        line_thickness.set(settings.line_thickness);
        min_area.set(settings.min_area);
        precision.set(settings.precision);
        pre_contrast.set(settings.pre_contrast);
        pre_brightness.set(settings.pre_brightness);
        pre_threshold.set(settings.pre_threshold);
        invert.set(settings.invert);
        seam_overlap.set(settings.seam_overlap);
        alphamax.set(settings.alphamax);
        turnpolicy.set(settings.turnpolicy);
        quantizer.set(quantizer_name(settings.quantizer).to_string());
        palette_mode.set(palette_mode_name(settings.palette_mode).to_string());
        remove_background.set(settings.remove_background);
        recover_checkerboard.set(settings.recover_checkerboard);
        monochrome.set(settings.monochrome);
        gradient_mode.set(
            match settings.gradient_mode {
                img2svg_core::settings::GradientMode::Auto => "auto",
                img2svg_core::settings::GradientMode::Off => "off",
                img2svg_core::settings::GradientMode::Linear => "linear",
                img2svg_core::settings::GradientMode::Radial => "radial",
                img2svg_core::settings::GradientMode::Mesh => "mesh",
                img2svg_core::settings::GradientMode::Averaged => "averaged",
            }
            .to_string(),
        );
        gradient_stops.set(settings.gradient_stops);
        gradient_angle.set(settings.gradient_angle);
        gradient_softness.set(settings.gradient_softness);
        gradient_complexity.set(settings.gradient_complexity);
        region_gradients.set(settings.region_gradients);
        tracer.set(
            match settings.tracer {
                img2svg_core::settings::Tracer::Potrace => "potrace",
                img2svg_core::settings::Tracer::Vtracer => "vtracer",
                img2svg_core::settings::Tracer::LayeredColor => "layered_color",
            }
            .to_string(),
        );
        preset.set(String::new());
    };

    let refresh_edits = move || {
        let Some(base) = base_svg.get_untracked() else {
            return;
        };
        let adjustments = Adjustments {
            brightness: brightness.get_untracked(),
            contrast: contrast.get_untracked(),
            saturation: saturation.get_untracked(),
            hue: hue.get_untracked(),
        };
        let polish_profile = if vector_polish_enabled.get_untracked() {
            img2svg_core::vector_polish::PolishProfile::Conservative
        } else {
            img2svg_core::vector_polish::PolishProfile::Off
        };
        let (polished, _) = img2svg_core::vector_polish::polish_svg(
            &base,
            img2svg_core::vector_polish::PolishOptions {
                profile: polish_profile,
            },
        );
        let cleaned = img2svg_core::svg::clean_paths(
            &polished,
            min_area.get_untracked() as f64,
            precision.get_untracked(),
        );
        let processed = img2svg_core::svg::post_process_paths(
            &cleaned,
            post_simplify.get_untracked() as f64 * 0.35,
            post_smooth.get_untracked(),
            precision.get_untracked(),
        );
        let edited = apply_edits(&processed, &layers.get_untracked(), &adjustments);
        let edited = if minify_export.get_untracked() {
            img2svg_core::export::minify_svg(&edited)
        } else {
            edited
        };
        if let Ok(blob) = blob_from_text(&edited, "image/svg+xml") {
            if let Ok(url) = web_sys::Url::create_object_url_with_blob(&blob) {
                if let Some(old) = preview_url.get_untracked() {
                    let _ = web_sys::Url::revoke_object_url(&old);
                }
                preview_url.set(Some(url));
            }
        }
        svg_text.set(Some(edited));
    };

    let push_layer_undo = move || {
        if let Some(base) = base_svg.get_untracked() {
            let current_layers = layers.get_untracked();
            layer_undo_stack.update(|stack| {
                if stack.len() >= 30 {
                    stack.remove(0);
                }
                stack.push((base, current_layers));
            });
        }
    };

    let undo_layer_edit = move || {
        let mut popped = None;
        layer_undo_stack.update(|stack| {
            popped = stack.pop();
        });
        if let Some((prev_svg, prev_layers)) = popped {
            base_svg.set(Some(prev_svg));
            layers.set(prev_layers);
            refresh_edits();
            status.set(("Undid last color layer edit.".to_string(), false));
        }
    };

    let layer_undo_key_listener = leptos::leptos_dom::helpers::window_event_listener(
        leptos::ev::keydown,
        move |event: web_sys::KeyboardEvent| {
            if editor_open.get_untracked()
                || !(event.ctrl_key() || event.meta_key())
                || event.shift_key()
                || !event.key().eq_ignore_ascii_case("z")
            {
                return;
            }
            if layer_undo_stack.get_untracked().is_empty() {
                return;
            }
            let in_text_input = web_sys::Event::target(&event)
                .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                .is_some_and(|el| {
                    let tag = el.tag_name();
                    tag.eq_ignore_ascii_case("TEXTAREA")
                        || (tag.eq_ignore_ascii_case("INPUT")
                            && el
                                .get_attribute("type")
                                .map(|ty| {
                                    matches!(
                                        ty.to_ascii_lowercase().as_str(),
                                        "text" | "search" | "url" | "email" | "number"
                                    )
                                })
                                .unwrap_or(true))
                });
            if in_text_input {
                return;
            }
            web_sys::Event::prevent_default(&event);
            undo_layer_edit();
        },
    );
    on_cleanup(move || {
        layer_undo_key_listener.remove();
    });

    let set_layer_color = move |original: [u8; 3], color: [u8; 3]| {
        push_layer_undo();
        layers.update(|list| {
            if let Some(layer) = list.iter_mut().find(|layer| layer.original == original) {
                layer.color = color;
            }
        });
        refresh_edits();
    };

    let set_layer_visible = move |original: [u8; 3], visible: bool| {
        push_layer_undo();
        layers.update(|list| {
            if let Some(layer) = list.iter_mut().find(|layer| layer.original == original) {
                layer.visible = visible;
            }
        });
        refresh_edits();
    };

    let delete_layer = move |original: [u8; 3]| {
        if let Some(base) = base_svg.get_untracked() {
            push_layer_undo();
            let mapped = img2svg_core::svg::map_path_fills(&base, |color| {
                if color == original {
                    None
                } else {
                    Some(color)
                }
            });
            let updated = img2svg_core::svg::compact_adjacent_fills(&mapped);
            base_svg.set(Some(updated));
            layers.update(|list| list.retain(|layer| layer.original != original));
            refresh_edits();
        }
    };

    let merge_layer = move |from: [u8; 3], into: [u8; 3]| {
        if from == into {
            return;
        }
        if let Some(base) = base_svg.get_untracked() {
            push_layer_undo();
            let mapped = img2svg_core::svg::map_path_fills(&base, |color| {
                if color == from {
                    Some(into)
                } else {
                    Some(color)
                }
            });
            let updated = img2svg_core::svg::compact_adjacent_fills(&mapped);
            base_svg.set(Some(updated));
            layers.update(|list| list.retain(|layer| layer.original != from));
            refresh_edits();
            status.set((
                format!(
                    "Merged #{:02x}{:02x}{:02x} into #{:02x}{:02x}{:02x}.",
                    from[0], from[1], from[2], into[0], into[1], into[2]
                ),
                false,
            ));
        }
    };

    let auto_simplify_layers = move || {
        if let Some(base) = base_svg.get_untracked() {
            if layers.get_untracked().len() <= 2 {
                return;
            }
            push_layer_undo();
            let (updated, before, after) = img2svg_core::svg::auto_simplify_colors(&base);
            base_svg.set(Some(updated.clone()));
            layers.set(
                unique_fills(&updated)
                    .into_iter()
                    .map(|color| LayerEdit {
                        original: color,
                        color,
                        visible: true,
                    })
                    .collect(),
            );
            refresh_edits();
            status.set((
                format!("Auto simplified {before} colors down to {after}."),
                false,
            ));
        }
    };

    let reset_edits = move || {
        push_layer_undo();
        brightness.set(100);
        contrast.set(100);
        saturation.set(100);
        hue.set(0);
        if let Some(orig) = original_svg.get_untracked() {
            base_svg.set(Some(orig.clone()));
            layers.set(
                unique_fills(&orig)
                    .into_iter()
                    .map(|color| LayerEdit {
                        original: color,
                        color,
                        visible: true,
                    })
                    .collect(),
            );
        } else {
            layers.update(|list| {
                for layer in list.iter_mut() {
                    layer.color = layer.original;
                    layer.visible = true;
                }
            });
        }
        refresh_edits();
    };

    let read_settings = move || Settings {
        quantize_k: colors.get_untracked(),
        resolution: resolution.get_untracked().min(MAX_TRACE_RESOLUTION),
        smoothing: smooth.get_untracked(),
        simplify: simplify.get_untracked(),
        cleanup: cleanup.get_untracked(),
        connect_lines: connect_lines.get_untracked(),
        line_thickness: line_thickness.get_untracked(),
        min_area: min_area.get_untracked(),
        precision: precision.get_untracked(),
        pre_contrast: pre_contrast.get_untracked(),
        pre_brightness: pre_brightness.get_untracked(),
        pre_threshold: pre_threshold.get_untracked(),
        invert: invert.get_untracked(),
        seam_overlap: seam_overlap.get_untracked(),
        alphamax: alphamax.get_untracked(),
        turnpolicy: turnpolicy.get_untracked(),
        quantizer: parse_quantizer(&quantizer.get_untracked()),
        palette_mode: parse_palette_mode(&palette_mode.get_untracked()),
        remove_background: remove_background.get_untracked(),
        recover_checkerboard: recover_checkerboard.get_untracked(),
        monochrome: monochrome.get_untracked(),
        tracer: match tracer.get_untracked().as_str() {
            "vtracer" => img2svg_core::settings::Tracer::Vtracer,
            "layered_color" => img2svg_core::settings::Tracer::LayeredColor,
            _ => img2svg_core::settings::Tracer::Potrace,
        },
        gradient_mode: match gradient_mode.get_untracked().as_str() {
            "off" => img2svg_core::settings::GradientMode::Off,
            "linear" => img2svg_core::settings::GradientMode::Linear,
            "radial" => img2svg_core::settings::GradientMode::Radial,
            "mesh" => img2svg_core::settings::GradientMode::Mesh,
            "averaged" => img2svg_core::settings::GradientMode::Averaged,
            _ => img2svg_core::settings::GradientMode::Auto,
        },
        gradient_stops: gradient_stops.get_untracked(),
        gradient_angle: gradient_angle.get_untracked(),
        gradient_softness: gradient_softness.get_untracked(),
        gradient_complexity: gradient_complexity.get_untracked(),
        region_gradients: region_gradients.get_untracked(),
    };

    let read_config_tracked = move || AppConfig {
        version: d_config_version(),
        settings: Settings {
            quantize_k: colors.get(),
            resolution: resolution.get().min(MAX_TRACE_RESOLUTION),
            smoothing: smooth.get(),
            simplify: simplify.get(),
            cleanup: cleanup.get(),
            connect_lines: connect_lines.get(),
            line_thickness: line_thickness.get(),
            min_area: min_area.get(),
            precision: precision.get(),
            pre_contrast: pre_contrast.get(),
            pre_brightness: pre_brightness.get(),
            pre_threshold: pre_threshold.get(),
            invert: invert.get(),
            seam_overlap: seam_overlap.get(),
            alphamax: alphamax.get(),
            turnpolicy: turnpolicy.get(),
            quantizer: parse_quantizer(&quantizer.get()),
            palette_mode: parse_palette_mode(&palette_mode.get()),
            remove_background: remove_background.get(),
            recover_checkerboard: recover_checkerboard.get(),
            monochrome: monochrome.get(),
            tracer: match tracer.get().as_str() {
                "vtracer" => img2svg_core::settings::Tracer::Vtracer,
                "layered_color" => img2svg_core::settings::Tracer::LayeredColor,
                _ => img2svg_core::settings::Tracer::Potrace,
            },
            gradient_mode: match gradient_mode.get().as_str() {
                "off" => img2svg_core::settings::GradientMode::Off,
                "linear" => img2svg_core::settings::GradientMode::Linear,
                "radial" => img2svg_core::settings::GradientMode::Radial,
                "mesh" => img2svg_core::settings::GradientMode::Mesh,
                "averaged" => img2svg_core::settings::GradientMode::Averaged,
                _ => img2svg_core::settings::GradientMode::Auto,
            },
            gradient_stops: gradient_stops.get(),
            gradient_angle: gradient_angle.get(),
            gradient_softness: gradient_softness.get(),
            gradient_complexity: gradient_complexity.get(),
            region_gradients: region_gradients.get(),
        },
        post_smooth: post_smooth.get(),
        post_simplify: post_simplify.get(),
        minify_export: minify_export.get(),
        export_scale: export_scale.get(),
        theme: theme.get(),
        history_limit: history_limit.get().clamp(1, 50),
        preview_bg: preview_modal_bg.get(),
        brightness: brightness.get(),
        contrast: contrast.get(),
        saturation: saturation.get(),
        hue: hue.get(),
        saved_presets: saved_presets.get(),
    };

    Effect::new(move |_| {
        let cfg = read_config_tracked();
        save_app_config(&cfg);
    });

    let apply_app_config = move |cfg: AppConfig| {
        apply_settings(cfg.settings.clamped());
        post_smooth.set(cfg.post_smooth.min(10));
        post_simplify.set(cfg.post_simplify.min(10));
        minify_export.set(cfg.minify_export);
        if matches!(cfg.export_scale, 1 | 2 | 4 | 8) {
            export_scale.set(cfg.export_scale);
        }
        if matches!(cfg.theme.as_str(), "system" | "light" | "dark") {
            theme.set(cfg.theme);
            apply_theme();
        }
        let limit = cfg.history_limit.clamp(1, 50);
        history_limit.set(limit);
        if let Some(storage) = local_storage() {
            let _ = web_sys::Storage::set_item(&storage, HISTORY_LIMIT_KEY, &limit.to_string());
        }
        if matches!(cfg.preview_bg.as_str(), "checker" | "light" | "dark") {
            preview_modal_bg.set(cfg.preview_bg);
        }
        brightness.set(cfg.brightness.clamp(0, 200));
        contrast.set(cfg.contrast.clamp(0, 200));
        saturation.set(cfg.saturation.clamp(0, 200));
        hue.set(cfg.hue.clamp(-180, 180));
        if !cfg.saved_presets.is_empty() {
            save_saved_presets(&cfg.saved_presets);
            saved_presets.set(cfg.saved_presets);
        }
        refresh_edits();
    };

    let detect = move |blob: web_sys::Blob| {
        let version = selection_version.get_untracked();
        let snapshot = read_settings();
        spawn_local(async move {
            if let Ok((width, height, data)) = decode_source(&blob, MAX_TRACE_RESOLUTION).await {
                if let Ok(image) = RgbaImage::new(width as usize, height as usize, data) {
                    if selection_version.get_untracked() == version {
                        let layer_limit = color_layer_limit(&image);
                        max_color_layers.set(layer_limit);
                        colors.update(|current| *current = (*current).min(layer_limit));
                    }
                    let mut expected_snapshot = snapshot.clone();
                    expected_snapshot.quantize_k = expected_snapshot
                        .quantize_k
                        .min(max_color_layers.get_untracked());
                    if selection_version.get_untracked() == version
                        && read_settings() == expected_snapshot
                    {
                        let mut suggested = suggest_settings(&image);
                        suggested.quantize_k =
                            suggested.quantize_k.min(max_color_layers.get_untracked());
                        // Auto-detected defaults stay at or below 900 px; the slider goes to 1500.
                        suggested.resolution = suggested.resolution.min(900);
                        let summary = match suggested.gradient_mode {
                            img2svg_core::settings::GradientMode::Linear => {
                                format!(
                                    "Detected linear gradient ({} stops).",
                                    suggested.gradient_stops
                                )
                            }
                            img2svg_core::settings::GradientMode::Radial => {
                                format!(
                                    "Detected radial gradient ({} stops).",
                                    suggested.gradient_stops
                                )
                            }
                            img2svg_core::settings::GradientMode::Mesh => {
                                format!(
                                    "Detected 2D mesh gradient ({} stops).",
                                    suggested.gradient_stops
                                )
                            }
                            _ if suggested.monochrome => {
                                format!(
                                    "Detected line art / B&W (Potrace, {} shades).",
                                    suggested.quantize_k
                                )
                            }
                            _ if suggested.tracer == img2svg_core::settings::Tracer::Vtracer => {
                                let rg = if suggested.region_gradients {
                                    " + shape gradients"
                                } else {
                                    ""
                                };
                                format!(
                                    "Detected rich illustration (VTracer, {} colors{rg}).",
                                    suggested.quantize_k
                                )
                            }
                            _ => {
                                format!(
                                    "Detected flat artwork (Potrace, {} colors).",
                                    suggested.quantize_k
                                )
                            }
                        };
                        apply_settings(suggested);
                        status.set((format!("{summary} Adjust anything before tracing."), false));
                    }
                }
            }
        });
    };

    let save_history = move |name: String, svg: String| {
        if svg.is_empty() || svg.len() > 2_000_000 {
            return;
        }
        let mut items = read_history();
        items.retain(|item| item.svg != svg);
        items.insert(
            0,
            HistoryItem {
                name,
                created: js_sys::Date::now(),
                svg,
            },
        );
        items.truncate(history_limit.get_untracked().clamp(1, 50));
        while items.iter().map(|item| item.svg.len()).sum::<usize>() > 4_500_000 {
            items.pop();
        }
        if let Some(storage) = local_storage() {
            if let Ok(text) = serde_json::to_string(&items) {
                let _ = web_sys::Storage::set_item(&storage, HISTORY_KEY, &text);
            }
        }
        history.set(items);
    };

    let load_history = move |item: HistoryItem| {
        layer_undo_stack.set(Vec::new());
        original_svg.set(Some(item.svg.clone()));
        base_svg.set(Some(item.svg.clone()));
        layers.set(
            unique_fills(&item.svg)
                .into_iter()
                .map(|color| LayerEdit {
                    original: color,
                    color,
                    visible: true,
                })
                .collect(),
        );
        brightness.set(100);
        contrast.set(100);
        saturation.set(100);
        hue.set(0);
        downloads_visible.set(true);
        history_open.set(false);
        refresh_edits();
        status.set((format!("Loaded {} from device history.", item.name), false));
    };

    let preview_over = RwSignal::new(false);
    let import_vector_file = move |file: web_sys::File| {
        let file_name = file.name();
        let display_name = file_name.clone();
        spawn_local(async move {
            let Ok(buffer) = JsFuture::from(file.array_buffer()).await else {
                status.set((
                    "Could not read the selected SVG/SVGZ file.".to_string(),
                    true,
                ));
                return;
            };
            let bytes = js_sys::Uint8Array::new(&buffer).to_vec();
            let svg = match img2svg_core::export::decode_svg_or_svgz(&bytes) {
                Ok(svg) => svg,
                Err(err) => {
                    status.set((format!("Could not import {display_name}: {err}"), true));
                    return;
                }
            };
            let stem = display_name
                .strip_suffix(".svgz")
                .or_else(|| display_name.strip_suffix(".SVGZ"))
                .or_else(|| display_name.strip_suffix(".svg"))
                .or_else(|| display_name.strip_suffix(".SVG"))
                .unwrap_or(&display_name)
                .to_string();
            if !stem.is_empty() {
                source_name.set(stem);
            }
            if let Ok(blob) = blob_from_bytes(svg.as_bytes(), "image/svg+xml") {
                if let Ok(url) = web_sys::Url::create_object_url_with_blob(&blob) {
                    if let Some(old) = original_url.get_untracked() {
                        let _ = web_sys::Url::revoke_object_url(&old);
                    }
                    original_url.set(Some(url));
                }
            }
            layer_undo_stack.set(Vec::new());
            original_svg.set(Some(svg.clone()));
            base_svg.set(Some(svg.clone()));
            layers.set(
                unique_fills(&svg)
                    .into_iter()
                    .map(|color| LayerEdit {
                        original: color,
                        color,
                        visible: true,
                    })
                    .collect(),
            );
            brightness.set(100);
            contrast.set(100);
            saturation.set(100);
            hue.set(0);
            zoom.set("1".to_string());
            pan_offset.set((0.0, 0.0));
            pan_mode.set(false);
            downloads_visible.set(true);
            mobile_panel.set("preview".to_string());
            refresh_edits();
            status.set((
                format!("Imported {display_name} into Vector Preview. Edit colors, post-processing, or export."),
                false,
            ));
        });
    };

    let clear_history = move || {
        if let Some(storage) = local_storage() {
            let _ = web_sys::Storage::remove_item(&storage, HISTORY_KEY);
        }
        history.set(Vec::new());
    };

    let delete_history = move |created: f64| {
        let mut items = read_history();
        items.retain(|item| item.created != created);
        if let Some(storage) = local_storage() {
            if let Ok(text) = serde_json::to_string(&items) {
                let _ = web_sys::Storage::set_item(&storage, HISTORY_KEY, &text);
            }
        }
        history.set(items);
    };

    let choose = move |blob: web_sys::Blob, name: String, size: f64| {
        let mime = web_sys::Blob::type_(&blob);
        if !mime.starts_with("image/") {
            status.set(("Choose a supported image file.".to_string(), true));
            return;
        }
        if size > MAX_FILE_SIZE {
            status.set(("Images must be 10 MB or smaller.".to_string(), true));
            return;
        }
        if let Some(old) = original_url.get_untracked() {
            let _ = web_sys::Url::revoke_object_url(&old);
        }
        match web_sys::Url::create_object_url_with_blob(&blob) {
            Ok(url) => original_url.set(Some(url)),
            Err(_) => {
                status.set(("The image could not be opened.".to_string(), true));
                return;
            }
        }
        selection_version.update(|version| *version += 1);
        max_color_layers.set(256);
        selected_sample_id.set(String::new());
        source_name.set(format!("{name} · {:.2} MB", size / 1024.0 / 1024.0));
        selected_file.set(Some(blob));
        downloads_visible.set(false);
        status.set((String::new(), false));
    };

    install_pwa_file_handler(choose, detect);

    let load_sample: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
        if sample_loading.get_untracked() {
            return;
        }
        sample_loading.set(true);
        let requested_id = selected_sample_id.get_untracked();
        status.set((
            if requested_id.is_empty() {
                "Loading a random sample…".to_string()
            } else {
                "Loading sample…".to_string()
            },
            false,
        ));
        let version = selection_version.get_untracked();
        let snapshot = read_settings();
        spawn_local(async move {
            let result = async {
                if sample_manifest.get_untracked().is_empty() {
                    let text = fetch_text("./samples/manifest.json").await?;
                    let manifest: Vec<SampleEntry> = serde_json::from_str(&text)
                        .map_err(|_| "Sample list could not be loaded.".to_string())?;
                    sample_manifest.set(manifest);
                }
                let manifest = sample_manifest.get_untracked();
                let sample = if requested_id.is_empty() {
                    let previous = previous_sample_id.get_untracked();
                    let choices: Vec<&SampleEntry> = manifest
                        .iter()
                        .filter(|sample| Some(&sample.id) != previous.as_ref())
                        .collect();
                    let index = (js_sys::Math::random() * choices.len() as f64) as usize;
                    choices
                        .get(index)
                        .copied()
                        .or_else(|| manifest.first())
                        .cloned()
                } else {
                    manifest
                        .iter()
                        .find(|sample| sample.id == requested_id)
                        .cloned()
                }
                .ok_or_else(|| "The requested sample is unavailable.".to_string())?;
                previous_sample_id.set(Some(sample.id.clone()));
                selected_sample_id.set(sample.id.clone());
                let path = sample
                    .file
                    .split('/')
                    .map(|part| {
                        js_sys::encode_uri_component(part)
                            .as_string()
                            .unwrap_or_else(|| part.to_string())
                    })
                    .collect::<Vec<_>>()
                    .join("/");
                let (mime, bytes) = fetch_bytes(&format!("./samples/{path}")).await?;
                let mime = if mime.starts_with("image/") {
                    mime
                } else {
                    "image/svg+xml".to_string()
                };
                let blob = blob_from_bytes(&bytes, &mime)
                    .map_err(|_| "The sample image could not be opened.".to_string())?;
                let filename = sample
                    .file
                    .rsplit('/')
                    .next()
                    .unwrap_or("sample")
                    .to_string();
                // The user picked a file while this request was in flight: keep theirs.
                if selection_version.get_untracked() != version {
                    return Ok(());
                }
                choose(blob.clone(), filename, bytes.len() as f64);
                selected_sample_id.set(sample.id.clone());
                if read_settings() == snapshot {
                    let mut settings = sample.settings.clone();
                    settings.simplify = 10;
                    apply_settings(settings);
                }
                let selected_version = selection_version.get_untracked();
                if let Ok((width, height, data)) = decode_source(&blob, MAX_TRACE_RESOLUTION).await
                {
                    if selection_version.get_untracked() == selected_version {
                        if let Ok(image) = RgbaImage::new(width as usize, height as usize, data) {
                            let limit = color_layer_limit(&image);
                            max_color_layers.set(limit);
                            colors.update(|current| *current = (*current).min(limit));
                        }
                    }
                }
                source_name.set(format!("{} · {}", sample.name, sample.category));
                status.set((
                    format!("{} Recommended settings loaded.", sample.description),
                    false,
                ));
                Ok::<(), String>(())
            }
            .await;
            if let Err(message) = result {
                status.set((message, true));
            }
            sample_loading.set(false);
        });
    });

    let trace = move || {
        if tracing.get_untracked() {
            return;
        }
        let Some(blob) = selected_file.get_untracked() else {
            return;
        };
        zoom.set("1".to_string());
        pan_mode.set(false);
        pan_offset.set((0.0, 0.0));
        pan_start.set(None);
        tracing.set(true);
        downloads_visible.set(false);
        status.set(("Tracing in your browser…".to_string(), false));
        let settings = read_settings();
        spawn_local(async move {
            match trace_blob(blob, settings).await {
                Ok(traced) => {
                    let fills = unique_fills(&traced.svg);
                    layers.set(
                        fills
                            .into_iter()
                            .map(|color| LayerEdit {
                                original: color,
                                color,
                                visible: true,
                            })
                            .collect(),
                    );
                    layer_undo_stack.set(Vec::new());
                    original_svg.set(Some(traced.svg.clone()));
                    base_svg.set(Some(traced.svg));
                    brightness.set(100);
                    contrast.set(100);
                    saturation.set(100);
                    hue.set(0);
                    refresh_edits();
                    save_history(
                        source_name.get_untracked(),
                        svg_text.get_untracked().unwrap_or_default(),
                    );
                    downloads_visible.set(true);
                    mobile_panel.set("preview".to_string());
                    status.set((
                        "Trace complete. Choose an export format to download.".to_string(),
                        false,
                    ));
                }
                Err(message) => status.set((message, true)),
            }
            tracing.set(false);
        });
    };

    let download = move |format: &'static str| {
        let Some(svg) = svg_text.get_untracked() else {
            return;
        };
        let Ok(format) = ExportFormat::parse(format) else {
            return;
        };
        match export(&svg, format, export_scale.get_untracked()) {
            Ok(bytes) => {
                if let Ok(blob) = blob_from_bytes(&bytes, format.mime()) {
                    download_blob(
                        &blob,
                        &format!("{}_IMG2SVG.{}", download_stamp(), format.extension()),
                    );
                    status.set((
                        format!("{} downloaded.", format.extension().to_uppercase()),
                        false,
                    ));
                }
            }
            Err(error) => status.set((error.to_string(), true)),
        }
    };

    let on_file_change = move |event: web_sys::Event| {
        if let Some(input) = web_sys::Event::target(&event)
            .and_then(|target| target.dyn_into::<web_sys::HtmlInputElement>().ok())
        {
            if let Some(file) =
                web_sys::HtmlInputElement::files(&input).and_then(|files| files.get(0))
            {
                let name = web_sys::File::name(&file);
                let size = web_sys::Blob::size(file.unchecked_ref::<web_sys::Blob>());
                let blob: web_sys::Blob = file.unchecked_into();
                choose(blob.clone(), name, size);
                detect(blob);
            }
            web_sys::HtmlInputElement::set_value(&input, "");
        }
    };

    let on_drop = move |event: web_sys::DragEvent| {
        web_sys::Event::prevent_default(&event);
        over.set(false);
        if let Some(file) = web_sys::DragEvent::data_transfer(&event)
            .and_then(|transfer| web_sys::DataTransfer::files(&transfer))
            .and_then(|files| files.get(0))
        {
            let name = web_sys::File::name(&file);
            let size = web_sys::Blob::size(file.unchecked_ref::<web_sys::Blob>());
            let blob: web_sys::Blob = file.unchecked_into();
            choose(blob.clone(), name, size);
            detect(blob);
        }
    };

    let on_source_context_menu = move |event: web_sys::MouseEvent| {
        web_sys::Event::prevent_default(&event);
        let viewport_width = web_sys::Window::inner_width(&window())
            .ok()
            .and_then(|value| value.as_f64())
            .unwrap_or(800.0);
        let viewport_height = web_sys::Window::inner_height(&window())
            .ok()
            .and_then(|value| value.as_f64())
            .unwrap_or(600.0);
        source_menu_position.set((
            (event.client_x() as f64).clamp(8.0, (viewport_width - 244.0).max(8.0)),
            (event.client_y() as f64).clamp(8.0, (viewport_height - 190.0).max(8.0)),
        ));
        source_menu_open.set(true);
        focus_source_context_menu();
    };

    let on_paste_source = move |_| {
        source_menu_open.set(false);
        focus_source_drop();
        let choose = choose;
        let detect = detect;
        spawn_local(async move {
            match clipboard_image().await {
                Ok((blob, mime)) => {
                    let size = web_sys::Blob::size(&blob);
                    choose(blob.clone(), format!("Pasted image ({mime})"), size);
                    detect(blob);
                }
                Err(message) => status.set((message, true)),
            }
        });
    };

    let on_copy_source = move |_| {
        source_menu_open.set(false);
        focus_source_drop();
        if let Some(blob) = selected_file.get_untracked() {
            match start_source_clipboard_write(blob) {
                Ok(write) => spawn_local(async move {
                    match JsFuture::from(write).await {
                        Ok(_) => status.set((
                            "Source image copied as PNG (maximum 700 px).".to_string(),
                            false,
                        )),
                        Err(_) => status.set((
                            "Clipboard access was denied; try Download source instead.".to_string(),
                            true,
                        )),
                    }
                }),
                Err(message) => status.set((message, true)),
            }
        }
    };

    let on_download_source = move |_| {
        source_menu_open.set(false);
        focus_source_drop();
        if let Some(blob) = selected_file.get_untracked() {
            let name = source_name
                .get_untracked()
                .split(" · ")
                .next()
                .unwrap_or("source-image")
                .to_string();
            let safe_name = if name.is_empty() {
                "source-image"
            } else {
                &name
            };
            download_blob(&blob, safe_name);
        }
    };

    let on_clear_source = move |_| {
        source_menu_open.set(false);
        focus_source_drop();
        if let Some(url) = original_url.get_untracked() {
            let _ = web_sys::Url::revoke_object_url(&url);
        }
        original_url.set(None);
        selected_file.set(None);
        source_name.set(String::new());
        downloads_visible.set(false);
        status.set(("Source image cleared.".to_string(), false));
    };

    let on_compare_move = move |event: web_sys::PointerEvent| {
        if web_sys::PointerEvent::pointer_type(&event) == "touch" {
            return;
        }
        let mouse = event.unchecked_ref::<web_sys::MouseEvent>();
        if dragging_compare.get_untracked() || web_sys::MouseEvent::buttons(mouse) != 0 {
            if let Some(lens_el) = lens_ref.get() {
                let style =
                    web_sys::HtmlElement::style(lens_el.unchecked_ref::<web_sys::HtmlElement>());
                let _ = web_sys::CssStyleDeclaration::set_property(&style, "display", "none");
            }
            return;
        }
        let (
            Some(stage_el),
            Some(shell_el),
            Some(lens_el),
            Some(lens_img_el),
            Some(before),
            Some(after),
        ) = (
            compare_ref.get(),
            preview_shell_ref.get(),
            lens_ref.get(),
            lens_img_ref.get(),
            before_image_ref.get(),
            after_image_ref.get(),
        )
        else {
            return;
        };
        let stage = web_sys::Element::get_bounding_client_rect(
            stage_el.unchecked_ref::<web_sys::Element>(),
        );
        let stage_rect = stage.unchecked_ref::<web_sys::DomRectReadOnly>();
        let shell = web_sys::Element::get_bounding_client_rect(
            shell_el.unchecked_ref::<web_sys::Element>(),
        );
        let shell_rect = shell.unchecked_ref::<web_sys::DomRectReadOnly>();
        let mouse = event.unchecked_ref::<web_sys::MouseEvent>();
        let client_x = web_sys::MouseEvent::client_x(mouse) as f64;
        let client_y = web_sys::MouseEvent::client_y(mouse) as f64;
        let x = client_x - web_sys::DomRectReadOnly::left(stage_rect);
        let y = client_y - web_sys::DomRectReadOnly::top(stage_rect);
        let stage_width = web_sys::DomRectReadOnly::width(stage_rect).max(1.0);
        let stage_height = web_sys::DomRectReadOnly::height(stage_rect).max(1.0);

        // Near the compare handle the slider wins: hide the lens so the
        // divider stays visible and grabbable.
        let line_x = stage_width * (compare_value.get_untracked() as f64 / 100.0);
        if (x - line_x).abs() < 32.0 && (y - stage_height / 2.0).abs() < 32.0 {
            let style =
                web_sys::HtmlElement::style(lens_el.unchecked_ref::<web_sys::HtmlElement>());
            let _ = web_sys::CssStyleDeclaration::set_property(&style, "display", "none");
            return;
        }

        let lens = lens_el.unchecked_ref::<web_sys::HtmlElement>();
        let style = web_sys::HtmlElement::style(lens);
        // Make sure lens is visible before reading its layout width/height.
        let _ = web_sys::CssStyleDeclaration::set_property(&style, "display", "block");
        let lens_width = web_sys::HtmlElement::offset_width(lens).max(1) as f64;
        let lens_height = web_sys::HtmlElement::offset_height(lens).max(1) as f64;

        // Position relative to .preview-shell so the lens can overlap outside .result bounds.
        let shell_x = client_x - web_sys::DomRectReadOnly::left(shell_rect);
        let shell_y = client_y - web_sys::DomRectReadOnly::top(shell_rect);
        let _ = web_sys::CssStyleDeclaration::set_property(
            &style,
            "left",
            &format!("{}px", shell_x - lens_width / 2.0),
        );
        let _ = web_sys::CssStyleDeclaration::set_property(
            &style,
            "top",
            &format!("{}px", shell_y - lens_height / 2.0),
        );

        let is_before = (x / stage_width) < (compare_value.get_untracked() as f64 / 100.0);
        let (source, url) = if is_before {
            (before, original_url.get_untracked().unwrap_or_default())
        } else {
            (after, preview_url.get_untracked().unwrap_or_default())
        };
        if url.is_empty() {
            let _ = web_sys::CssStyleDeclaration::set_property(&style, "display", "none");
            return;
        }
        // Measure the real, transformed image element. Rebuilding its bounds
        // from the stage misses the object-fit letterboxing and zoom transform,
        // which can leave the lens looking like an empty gray checkerboard.
        let source_rect =
            web_sys::Element::get_bounding_client_rect(source.unchecked_ref::<web_sys::Element>());
        let source_rect = source_rect.unchecked_ref::<web_sys::DomRectReadOnly>();
        let natural_width = web_sys::HtmlImageElement::natural_width(&source) as f64;
        let natural_height = web_sys::HtmlImageElement::natural_height(&source) as f64;
        if natural_width <= 0.0 || natural_height <= 0.0 {
            let _ = web_sys::CssStyleDeclaration::set_property(&style, "display", "none");
            return;
        }
        if web_sys::HtmlImageElement::src(&lens_img_el) != url {
            web_sys::HtmlImageElement::set_src(&lens_img_el, &url);
        }
        let fit = (web_sys::DomRectReadOnly::width(source_rect) / natural_width)
            .min(web_sys::DomRectReadOnly::height(source_rect) / natural_height);
        let disp_w = (natural_width * fit).max(1.0);
        let disp_h = (natural_height * fit).max(1.0);
        let content_left = web_sys::DomRectReadOnly::left(source_rect)
            + (web_sys::DomRectReadOnly::width(source_rect) - disp_w) / 2.0;
        let content_top = web_sys::DomRectReadOnly::top(source_rect)
            + (web_sys::DomRectReadOnly::height(source_rect) - disp_h) / 2.0;
        let rel_x = ((client_x - content_left) / disp_w).clamp(0.0, 1.0);
        let rel_y = ((client_y - content_top) / disp_h).clamp(0.0, 1.0);
        let mag_w = disp_w * 3.0;
        let mag_h = disp_h * 3.0;
        let lens_image_style =
            web_sys::HtmlElement::style(lens_img_el.unchecked_ref::<web_sys::HtmlElement>());
        for (property, value) in [
            ("width", format!("{mag_w:.1}px")),
            ("height", format!("{mag_h:.1}px")),
            (
                "left",
                format!("{:.1}px", (lens_width - 4.0) / 2.0 - rel_x * mag_w),
            ),
            (
                "top",
                format!("{:.1}px", (lens_height - 4.0) / 2.0 - rel_y * mag_h),
            ),
        ] {
            let _ = web_sys::CssStyleDeclaration::set_property(&lens_image_style, property, &value);
        }
    };

    let hide_lens = move |_event: web_sys::PointerEvent| {
        dragging_compare.set(false);
        if let Some(lens) = lens_ref.get() {
            let style = web_sys::HtmlElement::style(lens.unchecked_ref::<web_sys::HtmlElement>());
            let _ = web_sys::CssStyleDeclaration::set_property(&style, "display", "none");
        }
    };

    let range_input = move |event: web_sys::Event| -> Option<u32> {
        web_sys::Event::target(&event)
            .and_then(|target| target.dyn_into::<web_sys::HtmlInputElement>().ok())
            .map(|input| web_sys::HtmlInputElement::value(&input))
            .and_then(|value| value.parse::<u32>().ok())
    };
    let signed_range_input = move |event: web_sys::Event| -> Option<i32> {
        web_sys::Event::target(&event)
            .and_then(|target| target.dyn_into::<web_sys::HtmlInputElement>().ok())
            .map(|input| web_sys::HtmlInputElement::value(&input))
            .and_then(|value| value.parse::<i32>().ok())
    };

    let set_preset = move |name: &str| {
        let settings = match name {
            "fast" => (5u16, 600u32, 40u8, 15u8, 0u8),
            "balanced" => (8u16, 700u32, 20u8, 10u8, 0u8),
            "detailed" => (18u16, 700u32, 10u8, 5u8, 1u8),
            "ultra" => (32u16, 1200u32, 5u8, 1u8, 2u8),
            "black-white" => (2u16, 700u32, 20u8, 10u8, 0u8),
            "greyscale" => (8u16, 700u32, 20u8, 10u8, 0u8),
            _ => (8u16, 700u32, 20u8, 10u8, 0u8),
        };
        colors.set(settings.0.min(max_color_layers.get_untracked()));
        gradient_stops.set(0);
        resolution.set(settings.1.min(MAX_TRACE_RESOLUTION));
        smooth.set(settings.2);
        simplify.set(settings.3);
        cleanup.set(settings.4);
        monochrome.set(matches!(name, "black-white" | "greyscale"));
        if matches!(name, "black-white" | "greyscale") {
            palette_mode.set("balanced".to_string());
            gradient_mode.set("off".to_string());
        }
        preset.set(name.to_string());
    };

    let reset_defaults = move || {
        set_preset("balanced");
        palette_mode.set("balanced".to_string());
        tracer.set("potrace".to_string());
        vector_polish_enabled.set(false);
        remove_background.set(false);
        recover_checkerboard.set(false);
        monochrome.set(false);
        connect_lines.set(0);
        line_thickness.set(0);
        min_area.set(5);
        precision.set(0);
        // Note: min_area default is 5 px² (see Settings::default in core).
        pre_contrast.set(0);
        pre_brightness.set(0);
        pre_threshold.set(0);
        invert.set(false);
        seam_overlap.set(0);
        alphamax.set(1.0);
        turnpolicy.set(4);
        quantizer.set("histogram".to_string());
        post_smooth.set(0);
        post_simplify.set(0);
        minify_export.set(false);
        brightness.set(100);
        contrast.set(100);
        saturation.set(100);
        hue.set(0);
        gradient_mode.set("auto".to_string());
        gradient_stops.set(0);
        gradient_angle.set(-1);
        gradient_softness.set(55);
        gradient_complexity.set(0);
        region_gradients.set(false);
        zoom.set("1".to_string());
        pan_mode.set(false);
        pan_offset.set((0.0, 0.0));
        pan_start.set(None);
        compare_value.set(50);
        update_compare(50.0);
        refresh_edits();
    };

    // Kick off the initial sample after the first render.
    let initial_load_sample = Arc::clone(&load_sample);
    let random_sample = Arc::clone(&load_sample);
    let random_sample_in_box = Arc::clone(&random_sample);
    let initial = Closure::once_into_js(move || initial_load_sample());
    let _ = web_sys::Window::set_timeout_with_callback_and_timeout_and_arguments_0(
        &window(),
        initial.unchecked_ref::<js_sys::Function>(),
        0,
    );

    view! {
        <div class="wrap"
            on:keydown=move |event: web_sys::KeyboardEvent| if event.key() == "Escape" && share_open.get_untracked() && qr_svg.get_untracked().is_none() { event.prevent_default(); share_open.set(false); restore_share_focus(); }>
            <header class="hero">
                <div class="hero-brand">
                    <div class="brand-mark" aria-hidden="true">
                        <svg viewBox="0 0 40 40" width="38" height="38" fill="none">
                            <rect x="2" y="2" width="36" height="36" rx="10" fill="url(#brandBg)" stroke="#fbbf24" stroke-opacity="0.45" stroke-width="1.5"/>
                            <path d="M9 27l7-9 5 6 4-5 6 8H9z" fill="#0b0d17" fill-opacity="0.88"/>
                            <circle cx="27" cy="14" r="3" fill="#0b0d17" fill-opacity="0.88"/>
                            <defs>
                                <linearGradient id="brandBg" x1="2" y1="2" x2="38" y2="38" gradientUnits="userSpaceOnUse">
                                    <stop offset="0" stop-color="#f97316"/>
                                    <stop offset="1" stop-color="#fbbf24"/>
                                </linearGradient>
                            </defs>
                        </svg>
                    </div>
                    <div class="hero-copy">
                        <h1>"img"<span>"2svg"</span></h1>
                        <p class="tagline">
                            "Free, open source, non-AI raster-to-vector converter for that runs 100% client-side in your browser (nothing uploaded)."
                        </p>
                    </div>
                </div>
                <div class="hero-actions">
                    <label class="version-picker" title="Switch app version">
                        <span class="desktop-action-label">"Version"</span>
                        <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M8 4H5a2 2 0 0 0-2 2v3m18 0V6a2 2 0 0 0-2-2h-3M8 20H5a2 2 0 0 1-2-2v-3m18 0v3a2 2 0 0 1-2 2h-3"/><path d="M8 12h8m-4-4 4 4-4 4"/></svg>
                        <select class="version-select" aria-label="Switch app version"
                            on:change=move |event| {
                                if let Some(select) = web_sys::Event::target(&event).and_then(|target| target.dyn_into::<web_sys::HtmlSelectElement>().ok()) {
                                    let target = web_sys::HtmlSelectElement::value(&select);
                                    if !target.is_empty() {
                                        let _ = web_sys::Location::set_href(&web_sys::Window::location(&window()), &target);
                                    }
                                }
                            }>
                            <option value="">"Current (v" {env!("CARGO_PKG_VERSION")} ")"</option>
                            <For each=move || release_versions.get() key=|release| release.tag.clone() let(release)>
                                <option value=release.url.clone()>{release.tag.clone()}</option>
                            </For>
                        </select>
                    </label>
                    <a class="github-link" href="https://github.com/aliasfoxkde/img2svg" target="_blank" rel="noopener" title="Source on GitHub" aria-label="View source on GitHub"></a>
                    <a class="wiki-link" href="https://github.com/aliasfoxkde/img2svg/wiki" target="_blank" rel="noopener" title="Documentation Wiki" aria-label="Open documentation wiki">"?"</a>
                    <button class="theme-toggle header-icon-button" type="button" title=move || format!("Theme: {}", theme.get()) aria-label=move || format!("Theme: {}", theme.get()) on:click=move |_| cycle_theme()>
                        {move || match theme.get().as_str() {
                            "light" => view! { <><span aria-hidden="true">"☀"</span><span class="desktop-action-label">" Light"</span></> }.into_any(),
                            "dark" => view! { <><span aria-hidden="true">"☾"</span><span class="desktop-action-label">" Dark"</span></> }.into_any(),
                            _ => view! { <><span aria-hidden="true">"◐"</span><span class="desktop-action-label">" Auto"</span></> }.into_any(),
                        }}
                    </button>
                    <button id="historyToggle" class="theme-toggle history-toggle header-icon-button" type="button" title="History" aria-label="History" aria-controls="historyDrawer" aria-expanded=move || history_open.get().to_string()
                        on:click=move |_| history_open.update(|open| *open = !*open)>
                        <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="12" cy="12" r="9"/><path d="M12 7v5l3.5 2"/></svg>
                        <span class="desktop-action-label">"History"</span>
                        <span class="history-badge">{move || if history.get().is_empty() { String::new() } else { history.get().len().to_string() }}</span>
                    </button>
                </div>
            </header>
            <main class="grid">
                <div class="mobile-panel-tabs" role="tablist" aria-label="Workspace panels">
                    <button id="sourceTab" class="mobile-panel-tab" class:active=move || mobile_panel.get() == "source" type="button" role="tab" aria-controls="sourcePanel" aria-selected=move || (mobile_panel.get() == "source").to_string()
                        on:click=move |_| mobile_panel.set("source".to_string())
                        on:keydown=move |event: web_sys::KeyboardEvent| {
                            let target = match event.key().as_str() { "ArrowLeft" | "Home" => Some(("source", "sourceTab")), "ArrowRight" | "End" => Some(("preview", "previewTab")), _ => None };
                            if let Some((panel, id)) = target {
                                web_sys::Event::prevent_default(&event);
                                mobile_panel.set(panel.to_string());
                                if let Some(button) = document().get_element_by_id(id).and_then(|element| element.dyn_into::<web_sys::HtmlElement>().ok()) { let _ = button.focus(); }
                            }
                        }>
                        <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="3" y="3" width="18" height="18" rx="3"/><circle cx="8.5" cy="8.5" r="1.5"/><path d="M21 15l-5-5L5 21"/></svg>
                        "Source Image"
                    </button>
                    <button id="previewTab" class="mobile-panel-tab" class:active=move || mobile_panel.get() == "preview" type="button" role="tab" aria-controls="vectorPanel" aria-selected=move || (mobile_panel.get() == "preview").to_string()
                        on:click=move |_| mobile_panel.set("preview".to_string())
                        on:keydown=move |event: web_sys::KeyboardEvent| {
                            let target = match event.key().as_str() { "ArrowLeft" | "Home" => Some(("source", "sourceTab")), "ArrowRight" | "End" => Some(("preview", "previewTab")), _ => None };
                            if let Some((panel, id)) = target {
                                web_sys::Event::prevent_default(&event);
                                mobile_panel.set(panel.to_string());
                                if let Some(button) = document().get_element_by_id(id).and_then(|element| element.dyn_into::<web_sys::HtmlElement>().ok()) { let _ = button.focus(); }
                            }
                        }>
                        <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7-10-7-10-7Z"/><circle cx="12" cy="12" r="3"/></svg>
                        "Vector Preview"
                    </button>
                </div>
                <section id="sourcePanel" class="card source-card" class:mobile-panel-hidden=move || mobile_panel.get() != "source" role="tabpanel" aria-label="Source Image">
                    <div class="card-head card-head-split">
                        <div class="card-head-main">
                            <span class="card-icon" aria-hidden="true">
                                <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
                                    <rect x="3" y="3" width="18" height="18" rx="3"/>
                                    <circle cx="8.5" cy="8.5" r="1.5"/>
                                    <path d="M21 15l-5-5L5 21"/>
                                </svg>
                            </span>
                            <div>
                                <h2>"Source Image"</h2>
                                <p class="card-sub">"Upload or choose an image"</p>
                            </div>
                        </div>
                        <button id="editInput" class="btn edit-head-btn" type="button" disabled=move || selected_file.get().is_none() || tracing.get()
                            on:click=move |_| editor_open.set(true)>
                            <svg class="btn-icon" viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 20h9"/><path d="M16.5 3.5a2.1 2.1 0 1 1 3 3L7 19l-4 1 1-4Z"/></svg>
                            "Edit"
                        </button>
                    </div>
                    <div class="source-drop-wrap">
                        <label id="drop" class="drop" class:over=move || over.get()
                        tabindex="0"
                        on:dragover=move |event: web_sys::DragEvent| { web_sys::Event::prevent_default(&event); over.set(true); }
                        on:dragleave=move |_event: web_sys::DragEvent| { over.set(false); }
                        on:contextmenu=on_source_context_menu
                        on:keydown=move |event: web_sys::KeyboardEvent| {
                            if event.key() == "ContextMenu" || (event.key() == "F10" && event.shift_key()) {
                                web_sys::Event::prevent_default(&event);
                                source_menu_position.set((16.0, 16.0));
                                source_menu_open.set(true);
                                focus_source_context_menu();
                            } else if event.key() == "Escape" && source_menu_open.get_untracked() {
                                web_sys::Event::prevent_default(&event);
                                source_menu_open.set(false);
                            }
                        }
                        on:drop=on_drop>
                        <span>
                            {move || {
                                if original_url.get().is_some() {
                                    view! {
                                        <>
                                            <img class="thumb" src=move || original_url.get().unwrap_or_default() alt="Selected source image"/>
                                            <strong>{move || source_name.get()}</strong>
                                            <small>"Click to choose a different image"</small>
                                        </>
                                    }.into_any()
                                } else {
                                    view! {
                                        <>
                                            <span style="font-size:30px">"⇧"</span>
                                            <strong>"Choose or drop an image"</strong>
                                            <small>"PNG, JPG, WEBP, AVIF, GIF, TIFF · Up to 10 MB"</small>
                                        </>
                                    }.into_any()
                                }
                            }}
                            <input id="file" type="file" accept="image/*,.avif,.jxl,.webp,.gif,.tif,.tiff,.svg" on:change=on_file_change/>
                        </span>
                        </label>
                        <div class="source-box-actions">
                            <button id="sourceTrace" class="btn primary source-box-action source-trace-btn" type="button" aria-label="Trace image" title="Trace image"
                                disabled=move || selected_file.get().is_none() || tracing.get()
                                on:click=move |_| trace()>
                                <svg viewBox="0 0 24 24" width="15" height="15" fill="currentColor" aria-hidden="true"><path d="M6 4l14 8-14 8V4Z"/></svg>
                            </button>
                            <button id="sourceEdit" class="btn source-box-action source-edit-btn" type="button" aria-label="Edit source image" title="Edit source image" disabled=move || selected_file.get().is_none() || tracing.get()
                                on:click=move |_| editor_open.set(true)>
                                <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 20h9"/><path d="M16.5 3.5a2.1 2.1 0 1 1 3 3L7 19l-4 1 1-4Z"/></svg>
                            </button>
                            <button id="sourceRandom" class="btn source-box-action source-random-btn" type="button" aria-label="Load random sample" title="Load random sample"
                                disabled=move || sample_loading.get()
                                on:click=move |_| { selected_sample_id.set(String::new()); random_sample_in_box(); }>
                                <span class="source-box-emoji" aria-hidden="true">"🎲"</span>
                            </button>
                        </div>
                    </div>
                    {move || source_menu_open.get().then(|| view! {
                        <div class="source-context-backdrop" on:click=move |_| { source_menu_open.set(false); focus_source_drop(); }>
                            <div id="sourceContextMenu" class="source-context-menu" role="menu" aria-label="Source image actions" tabindex="-1"
                                style:left=move || format!("{}px", source_menu_position.get().0)
                                style:top=move || format!("{}px", source_menu_position.get().1)
                                on:keydown=move |event: web_sys::KeyboardEvent| if event.key() == "Escape" { event.prevent_default(); source_menu_open.set(false); focus_source_drop(); }
                                on:click=|event: web_sys::MouseEvent| event.stop_propagation()>
                                <button type="button" role="menuitem" on:click=on_paste_source>"Paste image from clipboard"</button>
                                <button type="button" role="menuitem" disabled=move || selected_file.get().is_none() on:click=on_copy_source>"Copy source image as PNG"</button>
                                <button type="button" role="menuitem" disabled=move || selected_file.get().is_none() on:click=on_download_source>"Download original image"</button>
                                <button type="button" role="menuitem" disabled=move || selected_file.get().is_none() on:click=on_clear_source>"Clear source image"</button>
                            </div>
                        </div>
                    })}
                    <details class="sample-library">
                        <summary>
                            "Browse all samples ("
                            <span>{move || sample_manifest.get().len()}</span>
                            ")"
                        </summary>
                        <div class="sample-grid" aria-label="Sample images">
                            <For
                                each=move || sample_manifest.get()
                                key=|sample| sample.id.clone()
                                children=move |sample| {
                                    let encoded_path = sample.file.split('/').map(|part| {
                                        js_sys::encode_uri_component(part).as_string().unwrap_or_else(|| part.to_string())
                                    }).collect::<Vec<_>>().join("/");
                                    let image_url = format!("./samples/{encoded_path}");
                                    let selected_id = sample.id.clone();
                                    let button_id = selected_id.clone();
                                    let sample_name = sample.name.clone();
                                    let sample_category = sample.category.clone();
                                    let load_sample = load_sample.clone();
                                    view! {
                                        <button class="sample-card" class:active=move || selected_sample_id.get() == selected_id
                                            type="button" title=sample.description
                                            on:click=move |_| { selected_sample_id.set(button_id.clone()); load_sample(); }>
                                            <img src=image_url alt="" loading="lazy"/>
                                            <span>{sample_name}</span>
                                            <small>{sample_category}</small>
                                        </button>
                                    }
                                }
                            />
                        </div>
                    </details>
                    <div class="preset-label">
                        <svg viewBox="0 0 24 24" width="14" height="14" fill="currentColor" aria-hidden="true"><path d="M13 2 3 14h7l-1 8 10-12h-7l1-8Z"/></svg>
                        "Quick Presets"
                    </div>
                    <div class="preset-row" aria-label="Quality presets">
                        <button class="preset" class:active=move || preset.get() == "fast" on:click=move |_| set_preset("fast")>"Fast"</button>
                        <button class="preset" class:active=move || preset.get() == "balanced" on:click=move |_| set_preset("balanced")>"Balanced"</button>
                        <button class="preset" class:active=move || preset.get() == "detailed" on:click=move |_| set_preset("detailed")>"Detailed"</button>
                        <button class="preset" class:active=move || preset.get() == "ultra" on:click=move |_| set_preset("ultra")>"Ultra"</button>
                        <button class="preset" class:active=move || preset.get() == "black-white" on:click=move |_| set_preset("black-white")>"B&W"</button>
                        <button class="preset" class:active=move || preset.get() == "greyscale" on:click=move |_| set_preset("greyscale")>"Greyscale"</button>
                        <button id="resetDefaults" class="preset section-reset" type="button" aria-label="Reset defaults" title="Reset defaults" on:click=move |_| reset_defaults()>
                            <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                                <path d="M3 12a9 9 0 1 0 2.64-6.36L3 8"/><path d="M3 3v5h5"/>
                            </svg>
                        </button>
                    </div>
                    <details class="advanced general-settings" name="source-options-accordion">
                        <summary><span class="summary-title"><svg class="summary-icon" viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8Z"/><path d="m19.4 15 .1.1a1.8 1.8 0 1 1-2.5 2.5l-.1-.1a1.8 1.8 0 0 0-3.1 1.3v.2a1.8 1.8 0 1 1-3.6 0v-.2a1.8 1.8 0 0 0-3.1-1.3l-.1.1a1.8 1.8 0 1 1-2.5-2.5l.1-.1a1.8 1.8 0 0 0-1.3-3.1h-.2a1.8 1.8 0 1 1 0-3.6h.2a1.8 1.8 0 0 0 1.3-3.1l-.1-.1a1.8 1.8 0 1 1 2.5-2.5l.1.1a1.8 1.8 0 0 0 3.1-1.3v-.2a1.8 1.8 0 1 1 3.6 0v.2a1.8 1.8 0 0 0 3.1 1.3l.1-.1a1.8 1.8 0 1 1 2.5 2.5l-.1.1a1.8 1.8 0 0 0 1.3 3.1h.2a1.8 1.8 0 1 1 0 3.6h-.2a1.8 1.8 0 0 0-1.3 3.1Z"/></svg>"General Settings"</span></summary>
                        <div class="controls">
                            <div class="control">
                                <label for="colors">"Color layers " <span id="colorsValue">{move || colors.get()}</span></label>
                                <input id="colors" type="range" min="2" max=move || max_color_layers.get().to_string() prop:value=move || colors.get().to_string()
                                    on:input=move |event| { if let Some(value) = range_input(event) { colors.set(value as u16); gradient_stops.set(0); preset.set(String::new()); } }/>
                            </div>
                            <div class="control">
                                <label for="resolution">"Trace resolution " <span id="resolutionValue">{move || format!("{} px", resolution.get())}</span></label>
                                <input id="resolution" type="range" min="500" max="1500" step="100" prop:value=move || resolution.get().to_string()
                                    on:input=move |event| { if let Some(value) = range_input(event) { resolution.set(value); preset.set(String::new()); } }/>
                            </div>
                            <div class="control">
                                <label for="smooth">"Curve smoothing " <span id="smoothValue">{move || smooth.get()}</span></label>
                                <input id="smooth" type="range" min="1" max="100" prop:value=move || smooth.get().to_string()
                                    on:input=move |event| { if let Some(value) = range_input(event) { smooth.set(value as u8); preset.set(String::new()); } }/>
                            </div>
                            <div class="control">
                                <label for="cleanup">"Line cleanup " <span id="cleanupValue">{move || cleanup.get()}</span></label>
                                <input id="cleanup" type="range" min="0" max="10" prop:value=move || cleanup.get().to_string()
                                    on:input=move |event| { if let Some(value) = range_input(event) { cleanup.set(value as u8); preset.set(String::new()); } }/>
                                <div class="hint">"Soften noisy edges before tracing."</div>
                            </div>
                        </div>
                    </details>
                    <details class="advanced" name="source-options-accordion">
                        <summary><span class="summary-title"><svg class="summary-icon" viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m12 14 4-4"/><path d="M3.34 19a10 10 0 1 1 17.32 0"/></svg>"Performance"</span></summary>
                        <div class="control">
                            <label for="simplify">"Remove tiny details " <span id="simplifyValue">{move || simplify.get()}</span></label>
                            <input id="simplify" type="range" min="1" max="20" prop:value=move || simplify.get().to_string()
                                on:input=move |event| { if let Some(value) = range_input(event) { simplify.set(value as u8); preset.set(String::new()); } }/>
                            <div class="hint">"Higher values skip more small specks and can improve tracing speed; lower values preserve fine detail."</div>
                        </div>
                        <div class="control">
                            <label for="minArea">"Remove specks " <span id="minAreaValue">{move || if min_area.get() == 0 { "off".to_string() } else { format!("< {} px²", min_area.get()) }}</span></label>
                            <input id="minArea" type="range" min="0" max="50" prop:value=move || min_area.get().to_string()
                                on:input=move |event| { if let Some(value) = range_input(event) { min_area.set(value); refresh_edits(); } }/>
                            <div class="hint">"Removes filled traced components smaller than the selected area from the SVG and every export. Default: less than 5 px²."</div>
                        </div>
                        <div class="control vector-polish-control">
                            <label for="vectorPolish"><input id="vectorPolish" type="checkbox" prop:checked=move || vector_polish_enabled.get()
                                on:change=move |event| {
                                    if let Some(input) = web_sys::Event::target(&event).and_then(|target| target.dyn_into::<web_sys::HtmlInputElement>().ok()) {
                                        vector_polish_enabled.set(web_sys::HtmlInputElement::checked(&input));
                                        refresh_edits();
                                    }
                                }/> "Remove redundant path segments"</label>
                            <div class="hint">"Removes only duplicate and exactly collinear path segments. It preserves curves, corners, fills, holes, and appearance. Enable it to reduce path count and SVG size when redundant points are present."</div>
                        </div>
                        <button id="resetPerformanceDefaults" class="preset section-reset" type="button" on:click=move |_| {
                            simplify.set(10);
                            min_area.set(5);
                            vector_polish_enabled.set(false);
                            preset.set(String::new());
                            refresh_edits();
                        }>
                            "Reset performance defaults"
                        </button>
                    </details>
                    <details class="advanced" name="source-options-accordion">
                        <summary><span class="summary-title"><svg class="summary-icon" viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9c.26.604.852.997 1.51 1H21a2 2 0 0 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1Z"/></svg>"Pre-processing"</span></summary>
                        <p class="hint">"Adjust the image before it is quantized and traced."</p>
                        <div class="controls">
                            <div class="control">
                                <label for="preContrast">"Input contrast " <span id="preContrastValue">{move || pre_contrast.get().to_string()}</span></label>
                                <input id="preContrast" type="range" min="-100" max="100" prop:value=move || pre_contrast.get().to_string()
                                    on:input=move |event| { if let Some(value) = signed_range_input(event) { pre_contrast.set(value); } }/>
                            </div>
                            <div class="control">
                                <label for="preBrightness">"Input brightness " <span id="preBrightnessValue">{move || pre_brightness.get().to_string()}</span></label>
                                <input id="preBrightness" type="range" min="-100" max="100" prop:value=move || pre_brightness.get().to_string()
                                    on:input=move |event| { if let Some(value) = signed_range_input(event) { pre_brightness.set(value); } }/>
                            </div>
                            <div class="control">
                                <label for="preThreshold">"Threshold " <span id="preThresholdValue">{move || if pre_threshold.get() == 0 { "off".to_string() } else { pre_threshold.get().to_string() }}</span></label>
                                <input id="preThreshold" type="range" min="0" max="254" prop:value=move || pre_threshold.get().to_string()
                                    on:input=move |event| { if let Some(value) = range_input(event) { pre_threshold.set(value); } }/>
                                <div class="hint">"0 keeps colors; higher values binarize before tracing."</div>
                            </div>
                        </div>
                        <label class="checkrow" style="margin-top:10px">
                            <input id="invertColors" type="checkbox" prop:checked=move || invert.get()
                                on:change=move |event| { if let Some(input) = web_sys::Event::target(&event).and_then(|target| target.dyn_into::<web_sys::HtmlInputElement>().ok()) { invert.set(web_sys::HtmlInputElement::checked(&input)); } }/>
                            <span>" Invert colors before tracing (white-on-black art)"</span>
                        </label>
                        <button class="preset section-reset" type="button" on:click=move |_| {
                            pre_contrast.set(0);
                            pre_brightness.set(0);
                            pre_threshold.set(0);
                            invert.set(false);
                        }>"Reset pre-processing"</button>
                    </details>
                    <details class="advanced" name="source-options-accordion">
                        <summary><span class="summary-title"><svg class="summary-icon" viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="13.5" cy="6.5" r=".5" fill="currentColor"/><circle cx="17.5" cy="10.5" r=".5" fill="currentColor"/><circle cx="8.5" cy="7.5" r=".5" fill="currentColor"/><circle cx="6.5" cy="12.5" r=".5" fill="currentColor"/><path d="M12 2C6.5 2 2 6.5 2 12s4.5 10 10 10c.926 0 1.648-.746 1.648-1.688 0-.437-.18-.835-.437-1.125-.29-.289-.438-.652-.438-1.125a1.64 1.64 0 0 1 1.668-1.668h1.996c3.051 0 5.555-2.503 5.555-5.554C21.965 6.012 17.461 2 12 2Z"/></svg>"Color controls"</span></summary>
                        <label class="checkrow">
                            <input id="monochrome" type="checkbox" prop:checked=move || monochrome.get()
                                on:change=move |event| { if let Some(input) = web_sys::Event::target(&event).and_then(|target| target.dyn_into::<web_sys::HtmlInputElement>().ok()) { monochrome.set(web_sys::HtmlInputElement::checked(&input)); } }/>
                            " Trace in grayscale"
                        </label>
                        <label class="checkrow">
                            <input id="removeBackground" type="checkbox" prop:checked=move || remove_background.get()
                                on:change=move |event| { if let Some(input) = web_sys::Event::target(&event).and_then(|target| target.dyn_into::<web_sys::HtmlInputElement>().ok()) { remove_background.set(web_sys::HtmlInputElement::checked(&input)); } }/>
                            " Remove the background color touching image edges"
                        </label>
                        <label class="checkrow">
                            <input id="recoverCheckerboard" type="checkbox" prop:checked=move || recover_checkerboard.get()
                                on:change=move |event| { if let Some(input) = web_sys::Event::target(&event).and_then(|target| target.dyn_into::<web_sys::HtmlInputElement>().ok()) { recover_checkerboard.set(web_sys::HtmlInputElement::checked(&input)); } }/>
                            " Recover baked-in checkerboard transparency"
                        </label>
                        <div class="hint" style="margin-left:24px">"Experimental: removes high-confidence gray checker cells enclosed by artwork. Pair with edge background removal for opaque screenshots."</div>
                        <div class="control" style="margin-top:14px">
                            <label for="tracer">"Tracer"</label>
                            <select id="tracer" class="btn" style="width:100%" prop:value=move || tracer.get()
                                on:change=move |event| {
                                    if let Some(select) = web_sys::Event::target(&event).and_then(|target| target.dyn_into::<web_sys::HtmlSelectElement>().ok()) {
                                        tracer.set(web_sys::HtmlSelectElement::value(&select));
                                    }
                                }>
                                <option value="potrace">"Potrace · layered masks (matches the original)"</option>
                                <option value="vtracer">"VTracer · smooth color tracing"</option>
                                <option value="layered_color">"Layered Color · experimental per-shape gradients"</option>
                            </select>
                            <div class="hint">"Potrace traces each color layer separately; VTracer handles rich color images smoothly. Layered Color segments shapes before palette reduction and fits independent gradients to qualifying regions."</div>
                        </div>
                        <div class="control" style="margin-top:14px">
                            <label for="paletteMode">"Palette selection"</label>
                            <select id="paletteMode" class="btn" style="width:100%" prop:value=move || palette_mode.get()
                                on:change=move |event| {
                                    if let Some(select) = web_sys::Event::target(&event).and_then(|target| target.dyn_into::<web_sys::HtmlSelectElement>().ok()) {
                                        palette_mode.set(web_sys::HtmlSelectElement::value(&select));
                                    }
                                }>
                                <option value="minimal">"Minimal · use fewer dominant colors"</option>
                                <option value="balanced">"Balanced · keep common colors"</option>
                                <option value="vivid">"Vivid · favor distinct colors"</option>
                            </select>
                            <div class="hint">"Minimal uses about half the Color Layers budget. Vivid spends more layers on colors that look different."</div>
                        </div>
                        <div class="control" style="margin-top:14px">
                            <label for="quantizer">"Color quantizer"</label>
                            <select id="quantizer" class="btn" style="width:100%" prop:value=move || quantizer.get()
                                on:change=move |event| {
                                    if let Some(select) = web_sys::Event::target(&event).and_then(|target| target.dyn_into::<web_sys::HtmlSelectElement>().ok()) {
                                        quantizer.set(web_sys::HtmlSelectElement::value(&select));
                                    }
                                }>
                                <option value="histogram">"Histogram · matches original converter"</option>
                                <option value="kmeans">"K-means · iterative clustering"</option>
                                <option value="oklab">"OKLab · perceptual color distance (experimental)"</option>
                            </select>
                        </div>
                        <button class="preset section-reset" type="button" on:click=move |_| {
                            monochrome.set(false);
                            remove_background.set(false);
                            recover_checkerboard.set(false);
                            tracer.set("potrace".to_string());
                            palette_mode.set("balanced".to_string());
                            quantizer.set("histogram".to_string());
                        }>"Reset color controls"</button>
                    </details>
                    <details class="advanced" name="source-options-accordion">
                        <summary><span class="summary-title"><svg class="summary-icon" viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 2.69l5.66 5.66a8 8 0 1 1-11.31 0Z"/></svg>"Gradient controls"</span></summary>
                        <div class="control" style="margin-top:10px">
                            <label for="gradientMode">"Gradient mode"</label>
                            <select id="gradientMode" class="btn" style="width:100%" prop:value=move || gradient_mode.get()
                                on:change=move |event| {
                                    if let Some(select) = web_sys::Event::target(&event).and_then(|target| target.dyn_into::<web_sys::HtmlSelectElement>().ok()) {
                                        gradient_mode.set(web_sys::HtmlSelectElement::value(&select));
                                    }
                                }>
                                <option value="auto">"Auto · detect linear, radial, or 2D mesh"</option>
                                <option value="off">"Off · always trace vector paths"</option>
                                <option value="linear">"Linear · single-direction ramp"</option>
                                <option value="radial">"Radial · center glow / vignette"</option>
                                <option value="mesh">"Mesh · 2D multi-color radial blend"</option>
                                <option value="averaged">"Averaged · stylized 2–3 stop smooth wash"</option>
                            </select>
                            <div class="hint">"Force a real SVG gradient or turn detection off for vector-only tracing."</div>
                        </div>
                        <div class="controls">
                            <div class="control">
                                <label for="gradientStops">"Gradient stops" <span>{move || { let v = gradient_stops.get(); if v == 0 { "auto".to_string() } else { v.to_string() } }}</span></label>
                                <input id="gradientStops" type="range" min="0" max="32" step="1" prop:value=move || gradient_stops.get().to_string()
                                    on:input=move |event| { if let Some(input) = web_sys::Event::target(&event).and_then(|target| target.dyn_into::<web_sys::HtmlInputElement>().ok()) { if let Ok(value) = web_sys::HtmlInputElement::value(&input).parse::<u16>() { gradient_stops.set(if value == 1 { 2 } else { value }); } } }/>
                                <div class="hint">"0 follows Color layers; higher adds smoother stops or denser mesh."</div>
                            </div>
                            <div class="control">
                                <label for="gradientAngle">"Linear angle" <span>{move || { let v = gradient_angle.get(); if v < 0 { "auto".to_string() } else { format!("{v}°") } }}</span></label>
                                <input id="gradientAngle" type="range" min="-1" max="359" step="1" prop:value=move || gradient_angle.get().to_string()
                                    on:input=move |event| { if let Some(input) = web_sys::Event::target(&event).and_then(|target| target.dyn_into::<web_sys::HtmlInputElement>().ok()) { if let Ok(value) = web_sys::HtmlInputElement::value(&input).parse::<i16>() { gradient_angle.set(value); } } }/>
                                <div class="hint">"-1 auto-detects the best linear ramp direction."</div>
                            </div>
                            <div class="control">
                                <label for="gradientSoftness">"Mesh softness" <span>{move || format!("{}%", gradient_softness.get())}</span></label>
                                <input id="gradientSoftness" type="range" min="10" max="100" step="5" prop:value=move || gradient_softness.get().to_string()
                                    on:input=move |event| { if let Some(input) = web_sys::Event::target(&event).and_then(|target| target.dyn_into::<web_sys::HtmlInputElement>().ok()) { if let Ok(value) = web_sys::HtmlInputElement::value(&input).parse::<u8>() { gradient_softness.set(value); } } }/>
                                <div class="hint">"Controls blend radius and falloff for 2D radial meshes."</div>
                            </div>
                            <div class="control">
                                <label for="gradientComplexity">"Complexity tolerance" <span>{move || { let v = gradient_complexity.get(); if v == 0 { "strict".to_string() } else { format!("{v}%") } }}</span></label>
                                <input id="gradientComplexity" type="range" min="0" max="100" step="5" prop:value=move || gradient_complexity.get().to_string()
                                    on:input=move |event| { if let Some(input) = web_sys::Event::target(&event).and_then(|target| target.dyn_into::<web_sys::HtmlInputElement>().ok()) { if let Ok(value) = web_sys::HtmlInputElement::value(&input).parse::<u8>() { gradient_complexity.set(value); } } }/>
                                <div class="hint">"Protects shapes/text inside gradients via local 8×8 edge detection; raise to allow whole-image gradients on busier art."</div>
                            </div>
                        </div>
                        <label class="checkrow">
                            <input id="regionGradients" type="checkbox" prop:checked=move || region_gradients.get()
                                on:change=move |event| { if let Some(input) = web_sys::Event::target(&event).and_then(|target| target.dyn_into::<web_sys::HtmlInputElement>().ok()) { region_gradients.set(web_sys::HtmlInputElement::checked(&input)); } }/>
                            <span>"Retain gradients inside traced shapes (complex images)"</span>
                        </label>
                        <button class="preset section-reset" type="button" on:click=move |_| {
                            gradient_mode.set("auto".to_string());
                            gradient_stops.set(0);
                            gradient_angle.set(-1);
                            gradient_softness.set(55);
                            gradient_complexity.set(0);
                            region_gradients.set(false);
                        }>"Reset gradients"</button>
                    </details>
                    <div id="estimate" class="estimate">{move || format!("{} color layers · {} px tracing · more layers and pixels take longer", colors.get(), resolution.get())}</div>
                    <div class="actions">
                        <button id="trace" class="btn primary" disabled=move || selected_file.get().is_none() || tracing.get() on:click=move |_| trace()>
                            <svg class="btn-icon" viewBox="0 0 24 24" width="14" height="14" fill="currentColor" aria-hidden="true"><path d="M6 4l14 8-14 8V4Z"/></svg>
                            "Trace Image"
                        </button>
                        <button id="sample" class="btn" disabled=move || sample_loading.get() on:click=move |_| { selected_sample_id.set(String::new()); random_sample(); }>{move || if sample_loading.get() { "Loading…" } else { "Random Sample" }}</button>
                        <button id="detect" class="btn" disabled=move || selected_file.get().is_none() || tracing.get()
                            on:click=move |_| { if let Some(blob) = selected_file.get_untracked() { detect(blob); } }>"Detect Settings"</button>
                    </div>
                    <div id="status" class="status" role="status" aria-live="polite"
                        class:is-error=move || status.get().1
                        class:is-success=move || {
                            let (msg, err) = status.get();
                            !err && !msg.is_empty() && (msg.contains("complete") || msg.contains("imported") || msg.contains("saved") || msg.contains("Detected"))
                        }>
                        {move || {
                            let (msg, err) = status.get();
                            if msg.is_empty() {
                                view! { <span></span> }.into_any()
                            } else if err {
                                view! { <span class="status-pill status-err"><span class="status-badge" aria-hidden="true">"✕"</span>{msg}</span> }.into_any()
                            } else if msg.contains("complete") || msg.contains("imported") || msg.contains("saved") || msg.contains("Detected") {
                                view! { <span class="status-pill status-ok"><span class="status-badge" aria-hidden="true">"✓"</span>{msg}</span> }.into_any()
                            } else {
                                view! { <span class="status-pill status-info">{msg}</span> }.into_any()
                            }
                        }}
                    </div>
                    <div class="progress" class:hidden=move || !tracing.get() role="progressbar" aria-label="Conversion in progress">
                        <div class="progress-bar"></div>
                    </div>
                </section>
                <section id="vectorPanel" class="card preview-card" class:mobile-panel-hidden=move || mobile_panel.get() != "preview" role="tabpanel" aria-label="Vector Preview">
                    <div class="card-head card-head-split">
                        <div class="card-head-main">
                            <span class="card-icon card-icon-preview" aria-hidden="true">
                                <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
                                    <path d="M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7-10-7-10-7Z"/>
                                    <circle cx="12" cy="12" r="3"/>
                                </svg>
                            </span>
                            <div>
                                <h2>"Vector Preview"</h2>
                                <p class="card-sub">"View and download your SVG"</p>
                            </div>
                        </div>
                        <div class="preview-toolbar" aria-label="Preview controls">
                            {
                                let preview_layout: RwSignal<&'static str> = RwSignal::new("fit");
                                view! {
                                    <button class="toolbar-fit-btn" class:active=move || zoom.get() == "1" && preview_layout.get() == "fit" type="button" title="Fit preview"
                                        on:click=move |_| {
                                            preview_layout.set("fit");
                                            zoom.set("1".to_string());
                                            pan_offset.set((0.0, 0.0));
                                            pan_mode.set(false);
                                            if let Some(el) = document().get_element_by_id("result") {
                                                let _ = el.class_list().remove_2("layout-horizontal", "layout-vertical");
                                            }
                                        }>"Fit"</button>
                                    <button class="icon-btn pan-toggle" class:active=move || pan_mode.get() type="button"
                                        title="Pan preview (zoom in, then drag)" aria-label="Pan preview" aria-pressed=move || pan_mode.get().to_string()
                                        disabled=move || zoom.get() == "1" || preview_url.get().is_none()
                                        on:click=move |_| pan_mode.update(|enabled| *enabled = !*enabled)>
                                        <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M8 12V5a2 2 0 0 1 4 0v6-2a2 2 0 0 1 4 0v2-1a2 2 0 0 1 4 0v5c0 4-2.5 7-7 7h-1c-2.2 0-3.8-1-5.2-2.7L3.7 15a2 2 0 0 1 3-2.6L8 14"/><path d="M12 11V9m4 2V9m4 3v-1"/></svg>
                                    </button>
                                    <button id="previewResizeHorizontal" class="icon-btn" class:active=move || preview_layout.get() == "horizontal" type="button"
                                        title="Resize preview horizontally" aria-label="Resize preview horizontally" aria-pressed=move || (preview_layout.get() == "horizontal").to_string()
                                        on:click=move |_| {
                                            let next = if preview_layout.get_untracked() == "horizontal" { "fit" } else { "horizontal" };
                                            preview_layout.set(next);
                                            if let Some(el) = document().get_element_by_id("result") {
                                                let list = el.class_list();
                                                let _ = list.remove_2("layout-horizontal", "layout-vertical");
                                                if next == "horizontal" {
                                                    let _ = list.add_1("layout-horizontal");
                                                }
                                            }
                                        }>
                                        <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m9 7-5 5 5 5"/><path d="m15 7 5 5-5 5"/></svg>
                                    </button>
                                    <button id="previewResizeVertical" class="icon-btn" class:active=move || preview_layout.get() == "vertical" type="button"
                                        title="Resize preview vertically" aria-label="Resize preview vertically" aria-pressed=move || (preview_layout.get() == "vertical").to_string()
                                        on:click=move |_| {
                                            let next = if preview_layout.get_untracked() == "vertical" { "fit" } else { "vertical" };
                                            preview_layout.set(next);
                                            if let Some(el) = document().get_element_by_id("result") {
                                                let list = el.class_list();
                                                let _ = list.remove_2("layout-horizontal", "layout-vertical");
                                                if next == "vertical" {
                                                    let _ = list.add_1("layout-vertical");
                                                }
                                            }
                                        }>
                                        <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m7 9 5-5 5 5"/><path d="m7 15 5 5 5-5"/></svg>
                                    </button>
                                    <select class="toolbar-select" aria-label="Preview scale" prop:value=move || zoom.get()
                                        on:change=move |event| {
                                            if let Some(select) = web_sys::Event::target(&event).and_then(|target| target.dyn_into::<web_sys::HtmlSelectElement>().ok()) {
                                                let value = web_sys::HtmlSelectElement::value(&select);
                                                zoom.set(value.clone());
                                                if value == "1" {
                                                    pan_mode.set(false);
                                                    pan_offset.set((0.0, 0.0));
                                                    pan_start.set(None);
                                                }
                                            }
                                        }>
                                        <option value="1">"100%"</option>
                                        <option value="1.5">"150%"</option>
                                        <option value="2">"200%"</option>
                                        <option value="3">"300%"</option>
                                        <option value="4">"400%"</option>
                                        <option value="5">"500%"</option>
                                    </select>
                                    <button class="icon-btn" type="button" title="Zoom in" aria-label="Zoom in"
                                        on:click=move |_| {
                                            let next = match zoom.get_untracked().as_str() {
                                                "1" => ("1.5", 1.5),
                                                "1.5" => ("2", 2.0),
                                                "2" => ("3", 3.0),
                                                "3" => ("4", 4.0),
                                                "4" => ("5", 5.0),
                                                _ => ("1", 1.0),
                                            };
                                            zoom.set(next.0.to_string());
                                            if next.0 == "1" {
                                                pan_offset.set((0.0, 0.0));
                                                pan_mode.set(false);
                                            }
                                        }>
                                        <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                                            <circle cx="11" cy="11" r="7"/>
                                            <path d="m21 21-4.3-4.3M11 8v6M8 11h6"/>
                                        </svg>
                                    </button>
                                    <button class="icon-btn" type="button" title="Full-screen SVG preview" aria-label="Full-screen SVG preview"
                                        disabled=move || preview_url.get().is_none()
                                        on:click=move |_| if preview_url.get_untracked().is_some() { preview_modal_open.set(true); }>
                                        <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                                            <path d="M8 3H5a2 2 0 0 0-2 2v3m18 0V5a2 2 0 0 0-2-2h-3m0 18h3a2 2 0 0 0 2-2v-3M3 16v3a2 2 0 0 0 2 2h3"/>
                                        </svg>
                                    </button>
                                }
                            }
                        </div>
                    </div>
                    <div class="preview-shell" node_ref=preview_shell_ref>
                    <input id="importSvgFile" class="hidden" type="file" accept=".svg,.svgz,image/svg+xml,application/gzip"
                        on:change=move |event| {
                            if let Some(input) = web_sys::Event::target(&event).and_then(|target| target.dyn_into::<web_sys::HtmlInputElement>().ok()) {
                                if let Some(file) = input.files().and_then(|list| list.get(0)) {
                                    import_vector_file(file);
                                }
                            }
                        }/>
                    <div id="result" class="result" class:over=move || preview_over.get()
                        on:dragover=move |event: web_sys::DragEvent| {
                            web_sys::Event::prevent_default(&event);
                            preview_over.set(true);
                        }
                        on:dragleave=move |_| {
                            preview_over.set(false);
                        }
                        on:drop=move |event: web_sys::DragEvent| {
                            web_sys::Event::prevent_default(&event);
                            preview_over.set(false);
                            if let Some(file) = event.data_transfer().and_then(|dt| dt.files()).and_then(|list| list.get(0)) {
                                import_vector_file(file);
                            }
                        }>
                        <div id="empty" class="empty" class:hidden=move || preview_url.get().is_some()>
                            <span>"Your vector preview will appear here"</span>
                            <button class="preset empty-import-btn" type="button"
                                on:click=move |_| {
                                    if let Some(input) = document().get_element_by_id("importSvgFile").and_then(|el| el.dyn_into::<web_sys::HtmlInputElement>().ok()) {
                                        input.set_value("");
                                        input.click();
                                    }
                                }>"Import SVG / SVGZ"</button>
                        </div>
                        <div id="compare" class="compare" style:--zoom=move || zoom.get()
                            style:--pan-x=move || format!("{}px", pan_offset.get().0)
                            style:--pan-y=move || format!("{}px", pan_offset.get().1)
                            class:zoomed=move || zoom.get() != "1" class:pan-active=move || pan_mode.get() || pan_start.get().is_some()
                            class:pan-dragging=move || pan_start.get().is_some() class:hidden=move || preview_url.get().is_none()
                            node_ref=compare_ref
                            on:pointerdown=move |event: web_sys::PointerEvent| {
                                let zoomed = zoom.get_untracked() != "1";
                                let target_is_slider = web_sys::Event::target(&event)
                                    .and_then(|target| target.dyn_into::<web_sys::HtmlElement>().ok())
                                    .is_some_and(|element| element.id() == "compareSlider");
                                let should_pan = (pan_mode.get_untracked() && event.button() == 0)
                                    || event.button() == 1;
                                if zoomed && !target_is_slider && should_pan {
                                    web_sys::Event::prevent_default(&event);
                                    hide_lens(event.clone());
                                    let (offset_x, offset_y) = pan_offset.get_untracked();
                                    pan_start.set(Some((event.pointer_id(), event.client_x() as f64, event.client_y() as f64, offset_x, offset_y)));
                                }
                            }
                            on:pointermove=move |event| {
                                if pan_start.get_untracked().is_none() {
                                    on_compare_move(event);
                                } else {
                                    hide_lens(event);
                                }
                            }
                            on:pointerleave=hide_lens on:pointercancel=hide_lens>
                            <img id="afterImage" node_ref=after_image_ref
                                src=move || preview_url.get().unwrap_or_else(|| PLACEHOLDER.to_string()) alt="Vector result"
                                on:load=move |event| {
                                    if let Some(image) = web_sys::Event::target(&event).and_then(|target| target.dyn_into::<web_sys::HtmlImageElement>().ok()) {
                                        let width = web_sys::HtmlImageElement::natural_width(&image).max(1);
                                        let height = web_sys::HtmlImageElement::natural_height(&image).max(1);
                                        if let Some(element) = compare_ref.get() {
                                            let style = web_sys::HtmlElement::style(element.unchecked_ref::<web_sys::HtmlElement>());
                                            let _ = web_sys::CssStyleDeclaration::set_property(&style, "aspect-ratio", &format!("{width} / {height}"));
                                        }
                                    }
                                }/>
                            <div id="beforeClip" class="before-clip" node_ref=before_clip_ref>
                                <img id="beforeImage" node_ref=before_image_ref src=move || original_url.get().unwrap_or_else(|| PLACEHOLDER.to_string()) alt="Original image"/>
                            </div>
                            <div id="compareLine" class="compare-line" node_ref=compare_line_ref>
                                <span class="compare-handle">"↔"</span>
                            </div>
                            <span class="compare-label before">"BEFORE"</span>
                            <span class="compare-label after">"AFTER"</span>
                            <input id="compareSlider" class="compare-range" type="range" min="0" max="100" aria-label="Compare original and vector"
                                prop:value=move || compare_value.get().to_string()
                                on:pointerdown=move |_| {
                                    dragging_compare.set(true);
                                    if let Some(lens) = lens_ref.get() {
                                        let style = web_sys::HtmlElement::style(lens.unchecked_ref::<web_sys::HtmlElement>());
                                        let _ = web_sys::CssStyleDeclaration::set_property(&style, "display", "none");
                                    }
                                }
                                on:pointerup=move |_| dragging_compare.set(false)
                                on:pointercancel=move |_| dragging_compare.set(false)
                                on:input=move |event| {
                                    if let Some(input) = web_sys::Event::target(&event).and_then(|target| target.dyn_into::<web_sys::HtmlInputElement>().ok()) {
                                        let value = web_sys::HtmlInputElement::value(&input).parse::<u32>().unwrap_or(50);
                                        compare_value.set(value);
                                        update_compare(value as f64);
                                    }
                                }/>
                        </div>
                    </div>
                    <div id="lens" class="lens" aria-hidden="true" node_ref=lens_ref>
                        <img class="lens-img" node_ref=lens_img_ref alt=""/>
                        <span class="lens-label">"3× zoom preview"</span>
                    </div>
                    <div id="downloads" class="downloads" class:hidden=move || !downloads_visible.get()>
                        <div class="export-row">
                            <button id="previewSvg" class="btn preview-icon-btn" type="button" aria-label="Preview" title="Preview"
                                on:click=move |_| if preview_url.get_untracked().is_some() {
                                    preview_modal_open.set(true);
                                }>
                                <svg class="btn-icon" viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7-10-7-10-7Z"/><circle cx="12" cy="12" r="3"/></svg>
                                <span class="desktop-action-label">"Preview"</span>
                            </button>
                            <button id="downloadSvg" class="btn primary download-icon-btn" type="button" aria-label="Download" title="Download" on:click=move |_| download("svg")>
                                <svg class="btn-icon" viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 3v12m0 0-4-4m4 4 4-4M4 17v2a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-2"/></svg>
                                <span class="desktop-action-label">"Download"</span>
                            </button>
                            <button id="importSvg" class="btn import-icon-btn" type="button" aria-label="Import SVG or SVGZ" title="Import SVG or SVGZ"
                                on:click=move |_| {
                                    if let Some(input) = document().get_element_by_id("importSvgFile").and_then(|el| el.dyn_into::<web_sys::HtmlInputElement>().ok()) {
                                        input.set_value("");
                                        input.click();
                                    }
                                }>
                                <svg class="btn-icon" viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 15V3m0 0-4 4m4-4 4 4M4 17v2a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-2"/></svg>
                                <span class="desktop-action-label">"Import"</span>
                            </button>
                            <button class="btn" on:click=move |_| download("svgz")>"SVGZ"</button>
                            <button class="btn" on:click=move |_| download("zip")>"ZIP"</button>
                        <div id="shareDisclosure" class="share-section share-disclosure"
                            on:pointerdown=|event: web_sys::PointerEvent| event.stop_propagation()>
                            <button id="shareTrigger" class="btn share-trigger" class:active=move || share_open.get() type="button"
                                aria-expanded=move || share_open.get().to_string()
                                aria-controls="shareActions"
                                on:click=move |_| share_open.update(|open| *open = !*open)>
                                "Share"
                            </button>
                            <div id="shareActions" class="share-menu" role="group" aria-label="Share actions" class:hidden=move || !share_open.get()
                                on:click=|event: web_sys::MouseEvent| event.stop_propagation()>
                                <div class="share-menu-header">
                                    <strong>"Share options"</strong>
                                    <button id="shareClose" class="share-close" type="button" aria-label="Close Share popup"
                                        on:click=move |_| { share_open.set(false); restore_share_focus(); }>
                                        <span aria-hidden="true">"×"</span>
                                    </button>
                                </div>
                                <div class="share-menu-group">
                                <span class="share-group-heading share-copy-heading">"Copy"</span>
                                <div class="share-menu-items">
                                <button class="preset" type="button" on:click=move |_| {
                                    let Some(svg) = svg_text.get_untracked() else {
                                        return;
                                    };
                                    copy_to_clipboard(svg, status, "SVG copied to clipboard.");
                                }>
                                    <svg class="btn-icon" viewBox="0 0 24 24" width="13" height="13" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="9" y="9" width="13" height="13" rx="2"/><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/></svg>
                                    "Copy SVG"
                                </button>
                                <button class="preset" type="button" on:click=move |_| {
                                    let Some(svg) = svg_text.get_untracked() else { return; };
                                    copy_to_clipboard(copy_svg_css(&svg), status, "CSS copied to clipboard.");
                                }>
                                    "Copy CSS"
                                </button>
                                <button class="preset" type="button" on:click=move |_| {
                                    let Some(svg) = svg_text.get_untracked() else { return; };
                                    let name = output_svg_name(&source_name.get_untracked());
                                    copy_to_clipboard(copy_svg_html(&svg, &name), status, "HTML copied to clipboard.");
                                }>
                                    "Copy HTML"
                                </button>
                                <button id="copyFireCraftLink" class="preset" type="button" on:click=move |_| {
                                    let Some(svg) = svg_text.get_untracked() else {
                                        return;
                                    };
                                    let name = output_svg_name(&source_name.get_untracked());
                                    match firecraft_direct_url(&svg, &name) {
                                        Ok((url, bytes)) => copy_to_clipboard(url, status, &format!("FireCraft link copied ({} KB).", bytes / 1024)),
                                        Err(error) => status.set((error.to_string(), true)),
                                    }
                                }>
                                    <svg class="btn-icon" viewBox="0 0 24 24" width="13" height="13" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M10 13a5 5 0 0 0 7.54.54l3-3a5 5 0 0 0-7.07-7.07l-1.72 1.71"/><path d="M14 11a5 5 0 0 0-7.54-.54l-3 3a5 5 0 0 0 7.07 7.07l1.71-1.71"/></svg>
                                    "Copy FireCraft Link"
                                </button>
                                </div>
                                </div>
                                <div class="share-menu-group">
                                <span class="share-group-heading share-share-heading">"Share"</span>
                                <div class="share-menu-items">
                                <button id="qrTrigger" class="preset" type="button"
                                    disabled=move || svg_text.get().as_ref().map(|svg| {
                                        let name = output_svg_name(&source_name.get());
                                        firecraft_direct_url(svg, &name).map_err(|error| error.to_string()).and_then(|(url, _)| qr_svg_for_url(&url)).is_err()
                                    }).unwrap_or(true)
                                    aria-label="QR Code. Requires a FireCraft link that fits one QR symbol."
                                    title="QR requires a direct FireCraft link that fits one QR symbol."
                                    on:click=move |event: web_sys::MouseEvent| {
                                    event.stop_propagation();
                                    let Some(svg) = svg_text.get_untracked() else { return; };
                                    let name = output_svg_name(&source_name.get_untracked());
                                    match firecraft_direct_url(&svg, &name).map_err(|error| error.to_string()).and_then(|(url, _)| qr_svg_for_url(&url).map(|image| (url, image))) {
                                        Ok((url, image)) => { qr_url.set(Some(url)); qr_svg.set(Some(image)); status.set(("QR code ready. Scanning opens this artwork in FireCraft Web.".to_string(), false)); if let Some(dialog) = document().get_element_by_id("qrDialog").and_then(|element| element.dyn_into::<web_sys::HtmlElement>().ok()) { let _ = dialog.focus(); } },
                                        Err(error) => status.set((error, true)),
                                    }
                                }>
                                    "QR Code"
                                </button>
                                </div>
                                </div>
                                <div class="share-menu-group">
                                <span class="share-group-heading share-firecraft-heading">"FireCraft"</span>
                                <div class="share-menu-items">
                                <button id="shareDevice" class="preset" type="button" on:click=move |_| {
                                    let Some(svg) = svg_text.get_untracked() else { return; };
                                    let name = output_svg_name(&source_name.get_untracked());
                                    match firecraft_direct_url(&svg, &name) {
                                        Ok((url, _)) => share_link(&name, &url, status),
                                        Err(error) => status.set((error.to_string(), true)),
                                    }
                                }>
                                    <svg class="btn-icon" viewBox="0 0 24 24" width="13" height="13" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="18" cy="5" r="3"/><circle cx="6" cy="12" r="3"/><circle cx="18" cy="19" r="3"/><line x1="8.59" y1="13.51" x2="15.42" y2="17.49"/><line x1="15.41" y1="6.51" x2="8.59" y2="10.49"/></svg>
                                    "Share via Device"
                                </button>
                                </div>
                                </div>
                            </div>
                        </div>
                        </div>
                        <Show when=move || qr_svg.get().is_some()>
                            <div class="qr-overlay" role="dialog" aria-modal="true" aria-labelledby="qrTitle" aria-describedby="qrDestination" on:click=move |_| { qr_svg.set(None); qr_url.set(None); share_open.set(true); restore_qr_focus(); } on:keydown=move |event: web_sys::KeyboardEvent| if event.key() == "Escape" { event.prevent_default(); event.stop_propagation(); qr_svg.set(None); qr_url.set(None); share_open.set(true); restore_qr_focus(); }>
                                <div id="qrDialog" class="qr-dialog" tabindex="-1" on:click=|event| event.stop_propagation() on:keydown=move |event: web_sys::KeyboardEvent| cycle_qr_focus(event)>
                                    <button id="qrClose" class="btn qr-close" type="button" aria-label="Close QR code" on:click=move |_| { qr_svg.set(None); qr_url.set(None); share_open.set(true); restore_qr_focus(); }>
                                        "Close"
                                    </button>
                                    <h2 id="qrTitle">"Scan to open in FireCraft Web"</h2>
                                    <img class="qr-preview" src=move || qr_svg.get().map(|svg| svg_data_uri(&svg)).unwrap_or_default() alt="QR code for the FireCraft artwork link" />
                                    <p id="qrDestination" class="qr-destination">{move || qr_url.get().unwrap_or_default()}</p>
                                    <div class="export-row">
                                        <button class="btn" type="button" on:click=move |_| if let Some(url) = qr_url.get_untracked() { copy_to_clipboard(url, status, "FireCraft link copied to clipboard."); }>{"Copy FireCraft Link"}</button>
                                        <button class="btn" type="button" on:click=move |_| if let Some(svg) = qr_svg.get_untracked() { download_data_url(&svg_data_uri(&svg), "firecraft-qr.svg"); }>"Download QR SVG"</button>
                                        <button class="btn" type="button" on:click=move |_| {
                                            let Some(url) = qr_url.get_untracked() else { return; };
                                            match qr_png_data_url(&url) {
                                                Ok(png) => download_data_url(&png, "firecraft-qr.png"),
                                                Err(error) => status.set((error, true)),
                                            }
                                        } id="qrLastAction">"Download QR PNG"</button>
                                    </div>
                                </div>
                            </div>
                        </Show>
                        <section class="export-section other-exports">
                            <h3>"Other export formats"</h3>
                            <p id="svgSizeEstimate" class="file-size-estimate">
                                "Estimated SVG file size: "
                                {move || svg_text.get().map(|svg| format_file_size(svg.len())).unwrap_or_else(|| "—".to_string())}
                                " · raster exports vary by format and scale"
                            </p>
                            <div class="export-scale">
                                <label for="exportScale">"Raster scale"</label>
                                <select id="exportScale" class="btn" prop:value=move || export_scale.get().to_string()
                                    on:change=move |event| {
                                        if let Some(select) = web_sys::Event::target(&event).and_then(|target| target.dyn_into::<web_sys::HtmlSelectElement>().ok()) {
                                            export_scale.set(web_sys::HtmlSelectElement::value(&select).parse().unwrap_or(1));
                                        }
                                    }>
                                    <option value="1">"1×"</option>
                                    <option value="2">"2×"</option>
                                    <option value="4">"4×"</option>
                                    <option value="8">"8×"</option>
                                </select>
                                <button id="openFireCraft" class="btn firecraft-btn" type="button"
                                    on:click=move |_| {
                                        let Some(svg) = svg_text.get_untracked() else {
                                            return;
                                        };
                                        let name = output_svg_name(&source_name.get_untracked());
                                        match open_in_firecraft(&svg, &name, status) {
                                            Ok(used_direct_link) => {
                                                let msg = if used_direct_link {
                                                    "Opened in FireCraft."
                                                } else {
                                                    "Opening in FireCraft… (waiting for FireCraft to finish loading)"
                                                };
                                                status.set((msg.to_string(), false));
                                            }
                                            Err(msg) => status.set((msg, true)),
                                        }
                                    }>
                                    <img class="firecraft-logo-icon" src="./firecraft-logo.svg" alt="" width="16" height="16"/>
                                    "Open in FireCraft"
                                </button>
                            </div>
                            <div class="export-row export-grid">
                                <button class="btn export-tile" on:click=move |_| download("png")><span>"PNG"</span></button>
                                <button class="btn export-tile" on:click=move |_| download("jpg")><span>"JPG"</span></button>
                                <button class="btn export-tile" on:click=move |_| download("webp")><span>"WEBP"</span></button>
                                <button class="btn export-tile" on:click=move |_| download("avif")><span>"AVIF"</span></button>
                                <button class="btn export-tile" on:click=move |_| download("tiff")><span>"TIFF"</span></button>
                                <button class="btn export-tile" on:click=move |_| download("pdf")><span>"PDF"</span></button>
                                <button class="btn export-tile" on:click=move |_| download("eps")><span>"EPS"</span></button>
                                <button class="btn export-tile" on:click=move |_| download("dxf")><span>"DXF"</span></button>
                                <button class="btn export-tile" disabled=move || !simple_gradient_available.get()
                                    title=move || if simple_gradient_available.get() { "Download the gradient as a CSS rule" } else { "CSS export needs a single linear or radial gradient (use Gradient mode)" }
                                    on:click=move |_| download("css")><span>"CSS"</span></button>
                                <button class="btn export-tile" disabled=move || !simple_gradient_available.get()
                                    title=move || if simple_gradient_available.get() { "Download the gradient as a standalone HTML page" } else { "HTML export needs a single linear or radial gradient (use Gradient mode)" }
                                    on:click=move |_| download("html")><span>"HTML"</span></button>
                            </div>
                        </section>
                    </div>
                    <details class="advanced line-polish" name="preview-options-accordion">
                        <summary><span class="summary-title"><svg class="summary-icon" viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m12 3-1.9 5.8a2 2 0 0 1-1.3 1.3L3 12l5.8 1.9a2 2 0 0 1 1.3 1.3L12 21l1.9-5.8a2 2 0 0 1 1.3-1.3L21 12l-5.8-1.9a2 2 0 0 1-1.3-1.3L12 3Z"/></svg>"Line polish"</span></summary>
                        <p class="hint">"Adjust line connections, stroke weight, and Potrace corner handling. Changes apply to the next trace."</p>
                        <div class="controls">
                            <div class="control">
                                <label for="connectLines">"Connect lines " <span id="connectLinesValue">{move || format!("{} px", connect_lines.get())}</span></label>
                                <input id="connectLines" type="range" min="0" max="4" prop:value=move || connect_lines.get().to_string()
                                    on:input=move |event| { if let Some(value) = range_input(event) { connect_lines.set(value as u8); preset.set(String::new()); } }/>
                                <div class="hint">"Bridges gaps and broken strokes before tracing."</div>
                            </div>
                            <div class="control">
                                <label for="seamOverlap">"Seam overlap " <span id="seamOverlapValue">{move || format!("{} px", seam_overlap.get())}</span></label>
                                <input id="seamOverlap" type="range" min="0" max="2" prop:value=move || seam_overlap.get().to_string()
                                    on:input=move |event| { if let Some(value) = range_input(event) { seam_overlap.set(value as u8); preset.set(String::new()); } }/>
                                <div class="hint">"Grows layers into their neighbors to hide hairline gaps; 0 keeps strokes crisp."</div>
                            </div>
                            <div class="control">
                                <label for="lineThickness">"Line thickness " <span id="lineThicknessValue">{move || format!("{:+}", line_thickness.get())}</span></label>
                                <input id="lineThickness" type="range" min="-3" max="3" prop:value=move || line_thickness.get().to_string()
                                    on:input=move |event| { if let Some(value) = signed_range_input(event) { line_thickness.set(value as i8); preset.set(String::new()); } }/>
                                <div class="hint">"Thicken or thin every traced layer."</div>
                            </div>
                            <div class="control">
                                <label for="alphamax">"Corner sharpness " <span id="alphamaxValue">{move || format!("{:.2}", alphamax.get())}</span></label>
                                <input id="alphamax" type="range" min="0" max="1.33" step="0.05" prop:value=move || format!("{:.2}", alphamax.get())
                                    on:input=move |event| {
                                        if let Some(input) = web_sys::Event::target(&event).and_then(|target| target.dyn_into::<web_sys::HtmlInputElement>().ok()) {
                                            if let Ok(value) = web_sys::HtmlInputElement::value(&input).parse::<f64>() {
                                                alphamax.set(value.clamp(0.0, 1.334));
                                            }
                                        }
                                    }/>
                                <div class="hint">"Potrace alphamax: 0 sharp corners, 1.33 very smooth curves."</div>
                            </div>
                            <div class="control control-full">
                                <label for="turnpolicy">"Turn policy"</label>
                                <div class="control-action-row">
                                    <select id="turnpolicy" class="btn" prop:value=move || turnpolicy.get().to_string()
                                        on:change=move |event| {
                                            if let Some(select) = web_sys::Event::target(&event).and_then(|target| target.dyn_into::<web_sys::HtmlSelectElement>().ok()) {
                                                turnpolicy.set(web_sys::HtmlSelectElement::value(&select).parse::<u8>().unwrap_or(4).min(6));
                                            }
                                        }>
                                        <option value="0">"Black"</option>
                                        <option value="1">"White"</option>
                                        <option value="2">"Left"</option>
                                        <option value="3">"Right"</option>
                                        <option value="4">"Minority (default)"</option>
                                        <option value="5">"Majority"</option>
                                        <option value="6">"Random"</option>
                                    </select>
                                    <button class="preset section-reset" type="button" on:click=move |_| {
                                        connect_lines.set(0);
                                        seam_overlap.set(0);
                                        line_thickness.set(0);
                                        alphamax.set(1.0);
                                        turnpolicy.set(4);
                                    }>"Reset line polish"</button>
                                </div>
                            </div>
                        </div>
                    </details>
                    <details class="advanced" name="preview-options-accordion">
                        <summary><span class="summary-title"><svg class="summary-icon" viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><line x1="4" y1="6" x2="20" y2="6"/><line x1="4" y1="12" x2="20" y2="12"/><line x1="4" y1="18" x2="20" y2="18"/><circle cx="8" cy="6" r="2" fill="#0d101b"/><circle cx="16" cy="12" r="2" fill="#0d101b"/><circle cx="10" cy="18" r="2" fill="#0d101b"/></svg>"Post-processing"</span></summary>
                        <p class="hint">"Clean the traced paths and adjust colors. Edits are included in every export."</p>
                        <div class="controls">
                            <div class="control">
                                <label for="precision">"Coordinate precision"</label>
                                <select id="precision" class="btn" prop:value=move || precision.get().to_string()
                                    on:change=move |event| {
                                        if let Some(select) = web_sys::Event::target(&event).and_then(|target| target.dyn_into::<web_sys::HtmlSelectElement>().ok()) {
                                            precision.set(web_sys::HtmlSelectElement::value(&select).parse().unwrap_or(0));
                                            refresh_edits();
                                        }
                                    }>
                                    <option value="0">"Keep full detail"</option>
                                    <option value="1">"0.1 px"</option>
                                    <option value="2">"1 px"</option>
                                </select>
                                <div class="hint">"Rounding shrinks the file and smooths jitter."</div>
                            </div>
                            <div class="control">
                                <label for="postSmooth">"Post smoothing " <span id="postSmoothValue">{move || { let v = post_smooth.get(); if v == 0 { "off".to_string() } else { v.to_string() } }}</span></label>
                                <input id="postSmooth" type="range" min="0" max="10" prop:value=move || post_smooth.get().to_string()
                                    on:input=move |event| { if let Some(value) = range_input(event) { post_smooth.set(value as u8); refresh_edits(); } }/>
                                <div class="hint">"Rounds sharp line corners into smooth cubic curves live."</div>
                            </div>
                            <div class="control">
                                <label for="postSimplify">"Post simplify " <span id="postSimplifyValue">{move || { let v = post_simplify.get(); if v == 0 { "off".to_string() } else { v.to_string() } }}</span></label>
                                <input id="postSimplify" type="range" min="0" max="10" prop:value=move || post_simplify.get().to_string()
                                    on:input=move |event| { if let Some(value) = range_input(event) { post_simplify.set(value as u8); refresh_edits(); } }/>
                                <div class="hint">"Drops redundant collinear nodes (RDP) to shrink paths live."</div>
                            </div>
                            <div class="control">
                                <label for="brightness">"Brightness " <span id="brightnessValue">{move || format!("{}%", brightness.get())}</span></label>
                                <input id="brightness" type="range" min="0" max="200" prop:value=move || brightness.get().to_string()
                                    on:input=move |event| { if let Some(value) = range_input(event) { brightness.set(value as i32); refresh_edits(); } }/>
                            </div>
                            <div class="control">
                                <label for="contrast">"Contrast " <span id="contrastValue">{move || format!("{}%", contrast.get())}</span></label>
                                <input id="contrast" type="range" min="0" max="200" prop:value=move || contrast.get().to_string()
                                    on:input=move |event| { if let Some(value) = range_input(event) { contrast.set(value as i32); refresh_edits(); } }/>
                            </div>
                            <div class="control">
                                <label for="saturation">"Saturation " <span id="saturationValue">{move || format!("{}%", saturation.get())}</span></label>
                                <input id="saturation" type="range" min="0" max="200" prop:value=move || saturation.get().to_string()
                                    on:input=move |event| { if let Some(value) = range_input(event) { saturation.set(value as i32); refresh_edits(); } }/>
                            </div>
                            <div class="control">
                                <label for="hue">"Hue " <span id="hueValue">{move || format!("{}°", hue.get())}</span></label>
                                <input id="hue" type="range" min="-180" max="180" prop:value=move || hue.get().to_string()
                                    on:input=move |event| {
                                        if let Some(input) = web_sys::Event::target(&event).and_then(|target| target.dyn_into::<web_sys::HtmlInputElement>().ok()) {
                                            hue.set(web_sys::HtmlInputElement::value(&input).parse::<i32>().unwrap_or(0));
                                            refresh_edits();
                                        }
                                    }/>
                            </div>
                            <div class="control control-reset-cell">
                                <button class="preset section-reset" type="button" on:click=move |_| {
                                    precision.set(0);
                                    post_smooth.set(0);
                                    post_simplify.set(0);
                                    brightness.set(100);
                                    contrast.set(100);
                                    saturation.set(100);
                                    hue.set(0);
                                    refresh_edits();
                                }>"Reset post-processing"</button>
                            </div>
                        </div>
                    </details>
                    <details class="advanced color-layers-section" name="preview-options-accordion">
                        <summary><span class="summary-title"><svg class="summary-icon" viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><polygon points="12 2 2 7 12 12 22 7 12 2"/><polyline points="2 17 12 22 22 17"/><polyline points="2 12 12 17 22 12"/></svg>{move || { let n = layers.get().len(); if n == 0 { "Color layers".to_string() } else { format!("Color layers ({n})") } }}</span></summary>
                        <p class="hint">"Tap a square to recolor, drag one color onto another to merge, or toggle visibility and remove layers — edits apply live to gradients too."</p>
                        {
                            let dragging_layer: RwSignal<Option<[u8; 3]>> = RwSignal::new(None);
                            let drop_target_layer: RwSignal<Option<[u8; 3]>> = RwSignal::new(None);
                            let layer_drag_start: RwSignal<Option<([u8; 3], f64, f64)>> = RwSignal::new(None);
                            let suppress_swatch_click: RwSignal<bool> = RwSignal::new(false);
                            let layer_move_listener = leptos::leptos_dom::helpers::window_event_listener(
                                leptos::ev::pointermove,
                                move |event: web_sys::PointerEvent| {
                                    if let Some((from, sx, sy)) = layer_drag_start.get_untracked() {
                                        let x = event.client_x() as f64;
                                        let y = event.client_y() as f64;
                                        if dragging_layer.get_untracked().is_some() || (x - sx).hypot(y - sy) > 8.0 {
                                            web_sys::Event::prevent_default(&event);
                                            dragging_layer.set(Some(from));
                                            suppress_swatch_click.set(true);
                                            let target = document()
                                                .element_from_point(x as f32, y as f32)
                                                .and_then(|el| el.closest("[data-layer-color]").ok().flatten())
                                                .and_then(|el| el.get_attribute("data-layer-color"))
                                                .and_then(|val| parse_color(&val))
                                                .filter(|&color| color != from);
                                            drop_target_layer.set(target);
                                        }
                                    }
                                },
                            );
                            let layer_up_listener = leptos::leptos_dom::helpers::window_event_listener(
                                leptos::ev::pointerup,
                                move |event: web_sys::PointerEvent| {
                                    let started = layer_drag_start.get_untracked();
                                    layer_drag_start.set(None);
                                    if let Some((from, _, _)) = started {
                                        if dragging_layer.get_untracked().is_some() {
                                            let x = event.client_x() as f32;
                                            let y = event.client_y() as f32;
                                            let into = drop_target_layer.get_untracked().or_else(|| {
                                                document()
                                                    .element_from_point(x, y)
                                                    .and_then(|el| el.closest("[data-layer-color]").ok().flatten())
                                                    .and_then(|el| el.get_attribute("data-layer-color"))
                                                    .and_then(|val| parse_color(&val))
                                                    .filter(|&color| color != from)
                                            });
                                            if let Some(into) = into {
                                                if from != into {
                                                    merge_layer(from, into);
                                                }
                                            }
                                        }
                                    }
                                    dragging_layer.set(None);
                                    drop_target_layer.set(None);
                                },
                            );
                            let layer_cancel_listener = leptos::leptos_dom::helpers::window_event_listener(
                                leptos::ev::pointercancel,
                                move |_| {
                                    layer_drag_start.set(None);
                                    dragging_layer.set(None);
                                    drop_target_layer.set(None);
                                },
                            );
                            on_cleanup(move || {
                                layer_move_listener.remove();
                                layer_up_listener.remove();
                                layer_cancel_listener.remove();
                            });
                            view! {
                                <div class="layer-grid layer-list" role="list" aria-label="Color layers">
                                    <For each=move || layers.get() key=|layer| layer.original children=move |layer| {
                                        let original = layer.original;
                                        let hex = format!("#{:02x}{:02x}{:02x}", original[0], original[1], original[2]);
                                        let hex_attr = hex.clone();
                                        let hex_fallback = hex.clone();
                                        let hex_swatch = hex.clone();
                                        let hex_label = hex.clone();
                                        let hex_picker = hex.clone();
                                        let hex_vis = hex.clone();
                                        let hex_del = hex.clone();
                                        view! {
                                            <div class="layer-tile"
                                                role="listitem"
                                                data-layer-color=hex_attr
                                                class:is-hidden=move || !layers.get().iter().find(|l| l.original == original).map(|l| l.visible).unwrap_or(true)
                                                class:is-dragging=move || dragging_layer.get() == Some(original)
                                                class:is-drop-target=move || drop_target_layer.get() == Some(original) && dragging_layer.get().is_some_and(|from| from != original)
                                                on:pointerdown=move |event: web_sys::PointerEvent| {
                                                    if event.button() != 0 && event.pointer_type() == "mouse" {
                                                        return;
                                                    }
                                                    let on_action_btn = web_sys::Event::target(&event)
                                                        .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                                                        .is_some_and(|el| el.closest("button").ok().flatten().is_some());
                                                    if on_action_btn {
                                                        return;
                                                    }
                                                    suppress_swatch_click.set(false);
                                                    layer_drag_start.set(Some((original, event.client_x() as f64, event.client_y() as f64)));
                                                }
                                            >
                                                <div class="layer-swatch"
                                                    role="button"
                                                    tabindex="0"
                                                    aria-label=format!("Recolor {hex_label}")
                                                    title=format!("Click to recolor {hex_picker}, or drag onto another color to merge")
                                                    style:background=move || {
                                                        layers.get().iter()
                                                            .find(|layer| layer.original == original)
                                                            .map(|layer| format!("#{:02x}{:02x}{:02x}", layer.color[0], layer.color[1], layer.color[2]))
                                                            .unwrap_or_else(|| hex_swatch.clone())
                                                    }
                                                    on:click=move |event: web_sys::MouseEvent| {
                                                        if suppress_swatch_click.get_untracked() {
                                                            suppress_swatch_click.set(false);
                                                            return;
                                                        }
                                                        if let Some(el) = web_sys::Event::current_target(&event)
                                                            .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
                                                            .and_then(|el| el.query_selector("input.layer-color-input").ok().flatten())
                                                            .and_then(|el| el.dyn_into::<web_sys::HtmlInputElement>().ok())
                                                        {
                                                            el.click();
                                                        }
                                                    }
                                                    on:keydown=move |event: web_sys::KeyboardEvent| {
                                                        if event.key() == "Enter" || event.key() == " " {
                                                            web_sys::Event::prevent_default(&event);
                                                            if let Some(el) = web_sys::Event::current_target(&event)
                                                                .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
                                                                .and_then(|el| el.query_selector("input.layer-color-input").ok().flatten())
                                                                .and_then(|el| el.dyn_into::<web_sys::HtmlInputElement>().ok())
                                                            {
                                                                el.click();
                                                            }
                                                        }
                                                    }>
                                                    <input class="layer-color-input" type="color"
                                                        tabindex="-1"
                                                        aria-hidden="true"
                                                        prop:value=move || {
                                                            layers.get().iter()
                                                                .find(|layer| layer.original == original)
                                                                .map(|layer| format!("#{:02x}{:02x}{:02x}", layer.color[0], layer.color[1], layer.color[2]))
                                                                .unwrap_or_else(|| hex_fallback.clone())
                                                        }
                                                        on:click=|event: web_sys::MouseEvent| event.stop_propagation()
                                                        on:input=move |event| {
                                                            if let Some(input) = web_sys::Event::target(&event).and_then(|target| target.dyn_into::<web_sys::HtmlInputElement>().ok()) {
                                                                if let Some(color) = parse_color(&web_sys::HtmlInputElement::value(&input)) {
                                                                    set_layer_color(original, color);
                                                                }
                                                            }
                                                        }/>
                                                </div>
                                                <div class="layer-tile-meta">
                                                    <span class="layer-hex">{move || {
                                                        layers.get().iter()
                                                            .find(|layer| layer.original == original)
                                                            .map(|layer| format!("#{:02x}{:02x}{:02x}", layer.color[0], layer.color[1], layer.color[2]))
                                                            .unwrap_or_else(|| hex.clone())
                                                    }}</span>
                                                    <div class="layer-tile-actions">
                                                        <button class="layer-mini-btn" type="button"
                                                            aria-label=move || {
                                                                let visible = layers.get().iter().find(|l| l.original == original).map(|l| l.visible).unwrap_or(true);
                                                                if visible { format!("Hide {hex_vis}") } else { format!("Show {hex_vis}") }
                                                            }
                                                            aria-pressed=move || {
                                                                (!layers.get().iter().find(|l| l.original == original).map(|l| l.visible).unwrap_or(true)).to_string()
                                                            }
                                                            on:click=move |_| {
                                                                let visible = layers.get_untracked().iter().find(|l| l.original == original).map(|l| l.visible).unwrap_or(true);
                                                                set_layer_visible(original, !visible);
                                                            }>
                                                            {move || {
                                                                let visible = layers.get().iter().find(|l| l.original == original).map(|l| l.visible).unwrap_or(true);
                                                                if visible {
                                                                    view! { <svg viewBox="0 0 24 24" width="13" height="13" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7-10-7-10-7Z"/><circle cx="12" cy="12" r="3"/></svg> }.into_any()
                                                                } else {
                                                                    view! { <svg viewBox="0 0 24 24" width="13" height="13" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M17.94 17.94A10.94 10.94 0 0 1 12 19c-6.5 0-10-7-10-7a21.8 21.8 0 0 1 5.06-5.94"/><path d="M9.9 4.24A10.94 10.94 0 0 1 12 5c6.5 0 10 7 10 7a21.8 21.8 0 0 1-3.17 4.49"/><path d="m1 1 22 22"/></svg> }.into_any()
                                                                }
                                                            }}
                                                        </button>
                                                        <button class="layer-mini-btn layer-remove-btn" type="button" aria-label=format!("Remove {hex_del}")
                                                            on:click=move |_| delete_layer(original)>
                                                            <svg viewBox="0 0 24 24" width="12" height="12" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" aria-hidden="true"><path d="M18 6 6 18"/><path d="m6 6 12 12"/></svg>
                                                        </button>
                                                    </div>
                                                </div>
                                            </div>
                                        }
                                    }/>
                                </div>
                            }
                        }
                        <div class="layer-footer-actions">
                            <button id="autoSimplifyColors" class="preset" type="button"
                                title="Automatically merge the closest similar colors and compact SVG layers"
                                disabled=move || layers.get().len() <= 2
                                on:click=move |_| auto_simplify_layers()>"Auto Simplify"</button>
                            <button id="undoColorEdit" class="preset" type="button"
                                title="Undo last color edit (Ctrl+Z)"
                                disabled=move || layer_undo_stack.get().is_empty()
                                on:click=move |_| undo_layer_edit()>"Undo"</button>
                            <button class="preset section-reset" type="button" on:click=move |_| reset_edits()>"Reset color edits"</button>
                        </div>
                    </details>
                    <div class="preview-modal-backdrop" class:open=move || preview_modal_open.get()
                        on:click=move |_| preview_modal_open.set(false)>
                        <div class="preview-modal" role="dialog" aria-modal="true" aria-label="SVG preview"
                            on:click=move |event: web_sys::MouseEvent| event.stop_propagation()>
                            <div class="preview-modal-head">
                                <div class="preview-modal-title">
                                    <strong>{move || {
                                        let name = source_name.get();
                                        if name.is_empty() { "SVG preview".to_string() } else { format!("{name} · SVG preview") }
                                    }}</strong>
                                    <span class="preview-modal-meta">{move || {
                                        svg_text.get()
                                            .map(|s| format!("{:.1} KB", s.len() as f64 / 1024.0))
                                            .unwrap_or_default()
                                    }}</span>
                                </div>
                                <div class="preview-modal-actions">
                                    <button class="preset" class:active=move || preview_modal_bg.get() == "checker" type="button"
                                        on:click=move |_| preview_modal_bg.set("checker".to_string())>"Checker"</button>
                                    <button class="preset" class:active=move || preview_modal_bg.get() == "light" type="button"
                                        on:click=move |_| preview_modal_bg.set("light".to_string())>"Light"</button>
                                    <button class="preset" class:active=move || preview_modal_bg.get() == "dark" type="button"
                                        on:click=move |_| preview_modal_bg.set("dark".to_string())>"Dark"</button>
                                    <a class="preset" href=move || preview_url.get().unwrap_or_else(|| "#".to_string())
                                        target="_blank" rel="noopener">"Open tab"</a>
                                    <button class="btn primary" type="button" on:click=move |_| download("svg")>"Download"</button>
                                </div>
                                <button class="history-close preview-modal-close" type="button" aria-label="Close preview"
                                    on:click=move |_| preview_modal_open.set(false)>"×"</button>
                            </div>
                            <div class=move || format!("preview-modal-body bg-{}", preview_modal_bg.get())>
                                <img src=move || preview_url.get().unwrap_or_else(|| PLACEHOLDER.to_string()) alt="SVG preview"/>
                            </div>
                        </div>
                    </div>
                    </div>
                </section>
                    <div class="history-backdrop" class:open=move || history_open.get() on:click=move |_| history_open.set(false)></div>
                    <aside id="historyDrawer" class="history-drawer" class:open=move || history_open.get() role="dialog" aria-label="History"
                        aria-hidden=move || (!history_open.get()).to_string()>
                        <div class="history-drawer-head">
                            <div class="history-heading">
                                "History"
                                <span class="history-count">{move || history.get().len()}</span>
                            </div>
                            <button class="history-close" type="button" aria-label="Close history" on:click=move |_| history_open.set(false)>"×"</button>
                        </div>
                        <p class="history-note">"Saved in this browser. Select a trace to restore it, or remove the ones you no longer need."</p>
                        <div class="history-list">
                        {move || {
                            if history.get().is_empty() {
                                view! {
                                    <div class="history-empty">
                                        <strong>"Nothing saved yet"</strong>
                                        <span>{move || format!("Each trace you convert is kept here, up to {}.", history_limit.get())}</span>
                                    </div>
                                }.into_any()
                            } else {
                                view! {
                                    <For each=move || history.get() key=|item| format!("{}-{}", item.created, item.name) children=move |item| {
                                        let for_click = item.clone();
                                        let for_delete = item.created;
                                        let thumbnail = format!(
                                            "data:image/svg+xml;charset=utf-8,{}",
                                            js_sys::encode_uri_component(&item.svg).as_string().unwrap_or_default()
                                        );
                                        let date = js_sys::Date::new(&JsValue::from_f64(item.created));
                                        let when = format!(
                                            "{:04}-{:02}-{:02} {:02}:{:02}",
                                            date.get_full_year(),
                                            date.get_month() + 1,
                                            date.get_date(),
                                            date.get_hours(),
                                            date.get_minutes()
                                        );
                                        let name = item.name.clone();
                                        view! {
                                            <div class="history-entry">
                                                <button class="history-open" type="button" on:click=move |_| load_history(for_click.clone())>
                                                    <img class="history-thumb" src=thumbnail alt=""/>
                                                    <span class="history-meta">
                                                        <span class="history-title">{name.clone()}</span>
                                                        <span class="history-time">{when.clone()}</span>
                                                    </span>
                                                </button>
                                                <button class="history-remove" type="button" aria-label="Remove saved trace" on:click=move |_| delete_history(for_delete)>"×"</button>
                                            </div>
                                        }
                                    }/>
                                }.into_any()
                            }
                        }}
                        </div>
                        <div class="history-drawer-foot">
                            <p class="history-storage">{move || {
                                let items = history.get();
                                let kb = items.iter().map(|i| i.svg.len()).sum::<usize>() / 1024;
                                format!("{} of {} saved · {kb} KB used", items.len(), history_limit.get())
                            }}</p>
                            <details class="history-settings">
                                <summary>"Settings & presets"</summary>
                                <div class="history-settings-grid">
                                    <button class="preset" type="button" on:click=move |_| {
                                        apply_settings(Settings {
                                            quantize_k: 2,
                                            resolution: 1200,
                                            smoothing: 8,
                                            simplify: 1,
                                            cleanup: 0,
                                            seam_overlap: 0,
                                            remove_background: true,
                                            monochrome: true,
                                            tracer: img2svg_core::settings::Tracer::Potrace,
                                            gradient_mode: img2svg_core::settings::GradientMode::Off,
                                            ..Settings::default()
                                        });
                                        history_open.set(false);
                                    }>"Line art B&W"</button>
                                    <button class="preset" type="button" on:click=move |_| {
                                        apply_settings(Settings {
                                            quantize_k: 4,
                                            resolution: 700,
                                            smoothing: 6,
                                            simplify: 1,
                                            cleanup: 0,
                                            seam_overlap: 0,
                                            palette_mode: PaletteMode::Vivid,
                                            tracer: img2svg_core::settings::Tracer::Potrace,
                                            gradient_mode: img2svg_core::settings::GradientMode::Off,
                                            ..Settings::default()
                                        });
                                        history_open.set(false);
                                    }>"Flat logo"</button>
                                    <button class="preset" type="button" on:click=move |_| {
                                        apply_settings(Settings {
                                            quantize_k: 24,
                                            resolution: 700,
                                            gradient_mode: img2svg_core::settings::GradientMode::Mesh,
                                            gradient_stops: 24,
                                            gradient_softness: 55,
                                            ..Settings::default()
                                        });
                                        history_open.set(false);
                                    }>"Smooth gradient"</button>
                                    <button class="preset" type="button" on:click=move |_| {
                                        apply_settings(Settings {
                                            quantize_k: 16,
                                            resolution: 700,
                                            tracer: img2svg_core::settings::Tracer::Vtracer,
                                            gradient_mode: img2svg_core::settings::GradientMode::Off,
                                            region_gradients: true,
                                            ..Settings::default()
                                        });
                                        history_open.set(false);
                                    }>"Complex + grad"</button>
                                    <button class="preset" type="button" on:click=move |_| {
                                        apply_settings(Settings {
                                            gradient_mode: img2svg_core::settings::GradientMode::Averaged,
                                            gradient_stops: 3,
                                            ..Settings::default()
                                        });
                                        history_open.set(false);
                                    }>"Stylized wash"</button>
                                    <button class="preset" type="button" on:click=move |_| {
                                        if let Ok(json) = serde_json::to_string_pretty(&read_config_tracked()) {
                                            if let Ok(blob) = blob_from_text(&json, "application/json") {
                                                download_blob(&blob, "img2svg-config.json");
                                            }
                                        }
                                    }>"Export config"</button>
                                    <label class="preset import-config-label">
                                        "Import config"
                                        <input type="file" accept=".json,application/json" style="display:none"
                                            on:change=move |event| {
                                                let input = web_sys::Event::target(&event).and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok());
                                                let Some(file) = input.as_ref().and_then(web_sys::HtmlInputElement::files).and_then(|f| f.get(0)) else {
                                                    return;
                                                };
                                                let blob: web_sys::Blob = file.into();
                                                if let Some(el) = input {
                                                    web_sys::HtmlInputElement::set_value(&el, "");
                                                }
                                                spawn_local(async move {
                                                    match JsFuture::from(web_sys::Blob::text(&blob)).await {
                                                        Ok(text) => {
                                                            let json = text.as_string().unwrap_or_default();
                                                            match parse_imported_config(&json) {
                                                                Ok(cfg) => {
                                                                    apply_app_config(cfg);
                                                                    history_open.set(false);
                                                                    status.set(("Config imported and saved to browser storage.".to_string(), false));
                                                                }
                                                                Err(err) => status.set((err, true)),
                                                            }
                                                        }
                                                        Err(_) => status.set(("Could not read config JSON file.".to_string(), true)),
                                                    }
                                                });
                                            }/>
                                    </label>
                                </div>
                                <div class="preset-save-row">
                                    <input type="text" class="preset-name-input" placeholder="Preset name…"
                                        prop:value=move || new_preset_name.get()
                                        on:input=move |event| {
                                            if let Some(input) = web_sys::Event::target(&event).and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok()) {
                                                new_preset_name.set(web_sys::HtmlInputElement::value(&input));
                                            }
                                        }/>
                                    <button class="preset" type="button" on:click=move |_| {
                                        let name = new_preset_name.get_untracked().trim().to_string();
                                        if name.is_empty() {
                                            return;
                                        }
                                        let settings = read_settings();
                                        let mut list = saved_presets.get_untracked();
                                        list.retain(|p| p.name != name);
                                        list.insert(0, SavedPreset { name, settings });
                                        list.truncate(24);
                                        save_saved_presets(&list);
                                        saved_presets.set(list);
                                        new_preset_name.set(String::new());
                                    }>"Save"</button>
                                </div>
                                <div class="saved-presets-list">
                                    <For each=move || saved_presets.get() key=|p| p.name.clone() children=move |p| {
                                        let apply_p = p.settings.clone();
                                        let del_name = p.name.clone();
                                        let label = p.name.clone();
                                        view! {
                                            <div class="saved-preset-row">
                                                <button class="preset" type="button" on:click=move |_| {
                                                    apply_settings(apply_p.clone());
                                                    history_open.set(false);
                                                }>{label}</button>
                                                <button class="history-remove" type="button" aria-label="Delete saved preset"
                                                    on:click=move |_| {
                                                        let mut list = saved_presets.get_untracked();
                                                        list.retain(|item| item.name != del_name);
                                                        save_saved_presets(&list);
                                                        saved_presets.set(list);
                                                    }>"×"</button>
                                            </div>
                                        }
                                    }/>
                                </div>
                                <button class="preset" type="button" style="margin-top:6px" on:click=move |_| {
                                    reset_defaults();
                                    history_open.set(false);
                                }>"Reset all defaults"</button>
                            </details>
                            <details class="history-settings">
                                <summary>"Preferences"</summary>
                                <div class="control" style="margin-top:8px">
                                    <label for="historyLimit">"Max history items " <span>{move || history_limit.get()}</span></label>
                                    <input id="historyLimit" type="range" min="1" max="50" prop:value=move || history_limit.get().to_string()
                                        on:input=move |event| {
                                            if let Some(value) = range_input(event) {
                                                let limit = (value as usize).clamp(1, 50);
                                                history_limit.set(limit);
                                                if let Some(storage) = local_storage() {
                                                    let _ = web_sys::Storage::set_item(&storage, HISTORY_LIMIT_KEY, &limit.to_string());
                                                }
                                                let mut items = history.get_untracked();
                                                if items.len() > limit {
                                                    items.truncate(limit);
                                                    if let Some(storage) = local_storage() {
                                                        if let Ok(text) = serde_json::to_string(&items) {
                                                            let _ = web_sys::Storage::set_item(&storage, HISTORY_KEY, &text);
                                                        }
                                                    }
                                                    history.set(items);
                                                }
                                            }
                                        }/>
                                </div>
                                <label class="checkrow" style="margin-top:6px">
                                    <input id="minifyExport" type="checkbox" prop:checked=move || minify_export.get()
                                        on:change=move |event| {
                                            if let Some(input) = web_sys::Event::target(&event).and_then(|target| target.dyn_into::<web_sys::HtmlInputElement>().ok()) {
                                                minify_export.set(web_sys::HtmlInputElement::checked(&input));
                                                refresh_edits();
                                            }
                                        }/>
                                    <span>"Minify SVG (strip metadata)"</span>
                                </label>
                                <div class="history-settings-grid">
                                    <button class="preset" type="button" on:click=move |_| {
                                        post_smooth.set(0);
                                        post_simplify.set(0);
                                        min_area.set(0);
                                        precision.set(0);
                                        brightness.set(100);
                                        contrast.set(100);
                                        saturation.set(100);
                                        hue.set(0);
                                        refresh_edits();
                                    }>"Reset post-proc"</button>
                                    <button class="preset" type="button" on:click=move |_| {
                                        let next = match theme.get_untracked().as_str() {
                                            "dark" => "light",
                                            "light" => "system",
                                            _ => "dark",
                                        };
                                        theme.set(next.to_string());
                                        apply_theme();
                                    }>{move || format!("Theme: {}", theme.get())}</button>
                                    <button class="preset" type="button" on:click=move |_| {
                                        let next = match preview_modal_bg.get_untracked().as_str() {
                                            "checker" => "light",
                                            "light" => "dark",
                                            _ => "checker",
                                        };
                                        preview_modal_bg.set(next.to_string());
                                    }>{move || format!("Preview bg: {}", preview_modal_bg.get())}</button>
                                    <button class="preset" type="button" on:click=move |_| {
                                        let next = match export_scale.get_untracked() {
                                            1 => 2,
                                            2 => 4,
                                            4 => 8,
                                            _ => 1,
                                        };
                                        export_scale.set(next);
                                    }>{move || format!("Export scale: {}×", export_scale.get())}</button>
                                    <button class="preset" type="button" on:click=move |_| {
                                        let next = if tracer.get_untracked() == "vtracer" {
                                            "potrace"
                                        } else {
                                            "vtracer"
                                        };
                                        tracer.set(next.to_string());
                                    }>{move || format!("Tracer: {}", tracer.get())}</button>
                                    <button class="preset" type="button" on:click=move |_| {
                                        let next = match quantizer.get_untracked().as_str() {
                                            "histogram" => "kmeans",
                                            "kmeans" => "oklab",
                                            _ => "histogram",
                                        };
                                        quantizer.set(next.to_string());
                                    }>{move || format!("Quantizer: {}", quantizer.get())}</button>
                                    <button class="preset" type="button" disabled=move || saved_presets.get().is_empty()
                                        on:click=move |_| {
                                            save_saved_presets(&[]);
                                            saved_presets.set(Vec::new());
                                        }>"Clear presets"</button>
                                </div>
                                <p class="hint" style="margin-top:6px">"All options & preferences auto-save to browser storage."</p>
                            </details>
                            <button class="preset" type="button" disabled=move || history.get().is_empty() on:click=move |_| clear_history()>"Clear all"</button>
                        </div>
                    </aside>
            </main>
            <editor::InputEditorModal
                open=editor_open
                source_url=original_url
                bg=preview_modal_bg
                on_apply=Callback::new(move |(blob, url): (web_sys::Blob, String)| {
                    if let Some(old) = original_url.get_untracked() {
                        let _ = web_sys::Url::revoke_object_url(&old);
                    }
                    selected_file.set(Some(blob));
                    original_url.set(Some(url));
                    selection_version.update(|v| *v = v.wrapping_add(1));
                    status.set(("Input edits applied — click Trace Image to vectorize.".to_string(), false));
                })
            />
            <footer class="app-footer">
                <div class="footer-brand">
                    <img class="firecraft-logo-icon" src="./firecraft-logo.svg" alt="" width="16" height="16"/>
                    <strong>"img"<span>"2svg"</span></strong>
                    <span class="footer-sep">"|"</span>
                    <span class="footer-tagline">"Fast. Powerful. Local. Free."</span>
                </div>
                <div class="footer-links">
                    <a href="https://github.com/aliasfoxkde/img2svg" target="_blank" rel="noopener">"Open Source"</a>
                    <span>"·"</span>
                    <a href="https://github.com/aliasfoxkde/img2svg/wiki" target="_blank" rel="noopener">"Wiki"</a>
                    <span>"·"</span>
                    <a href="https://github.com/aliasfoxkde/FireCraft" target="_blank" rel="noopener">"FireCraft Compatible"</a>
                </div>
            </footer>
        </div>
    }
}

fn download_data_url(data: &str, filename: &str) {
    if let Ok(element) = document().create_element("a") {
        if let Ok(anchor) = element.dyn_into::<web_sys::HtmlAnchorElement>() {
            anchor.set_href(data);
            anchor.set_download(filename);
            anchor.click();
        }
    }
}

fn restore_qr_focus() {
    let callback = Closure::once_into_js(|| {
        if let Some(trigger) = document()
            .get_element_by_id("qrTrigger")
            .and_then(|element| element.dyn_into::<web_sys::HtmlElement>().ok())
        {
            let _ = trigger.focus();
        }
    });
    let _ = web_sys::Window::set_timeout_with_callback_and_timeout_and_arguments_0(
        &window(),
        callback.unchecked_ref::<js_sys::Function>(),
        0,
    );
}

fn cycle_qr_focus(event: web_sys::KeyboardEvent) {
    if event.key() != "Tab" {
        return;
    }
    let target_id = event
        .target()
        .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
        .map(|target| web_sys::Element::id(&target))
        .unwrap_or_default();
    let focus_id = if event.shift_key() && (target_id == "qrDialog" || target_id == "qrClose") {
        Some("qrLastAction")
    } else if !event.shift_key() && (target_id == "qrDialog" || target_id == "qrLastAction") {
        Some("qrClose")
    } else {
        None
    };
    if let Some(id) = focus_id {
        event.prevent_default();
        if let Some(element) = document()
            .get_element_by_id(id)
            .and_then(|element| element.dyn_into::<web_sys::HtmlElement>().ok())
        {
            let _ = element.focus();
        }
    }
}

fn close_share_if_outside(
    target: Option<web_sys::EventTarget>,
    share_open: RwSignal<bool>,
    qr_svg: RwSignal<Option<String>>,
) {
    if qr_svg.get_untracked().is_some() {
        return;
    }
    let inside = target
        .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
        .and_then(|element| element.closest("#shareDisclosure").ok().flatten())
        .is_some();
    if !inside {
        share_open.set(false);
    }
}

fn restore_share_focus() {
    if let Some(trigger) = document()
        .query_selector(".share-trigger")
        .ok()
        .flatten()
        .and_then(|element| element.dyn_into::<web_sys::HtmlElement>().ok())
    {
        let _ = trigger.focus();
    }
}

fn copy_to_clipboard(text: String, status: RwSignal<(String, bool)>, ok_msg: &str) {
    let ok_msg = ok_msg.to_string();
    let nav = window().navigator();
    let Ok(clip) = js_sys::Reflect::get(&nav, &JsValue::from_str("clipboard")) else {
        status.set(("Clipboard unavailable in this browser.".to_string(), true));
        return;
    };
    let Ok(write_fn) = js_sys::Reflect::get(&clip, &JsValue::from_str("writeText"))
        .and_then(|v| v.dyn_into::<js_sys::Function>())
    else {
        status.set(("Clipboard unavailable in this browser.".to_string(), true));
        return;
    };
    let Ok(promise) = write_fn
        .call1(&clip, &JsValue::from_str(&text))
        .and_then(|v| v.dyn_into::<js_sys::Promise>())
    else {
        status.set(("Could not copy to clipboard.".to_string(), true));
        return;
    };
    spawn_local(async move {
        match JsFuture::from(promise).await {
            Ok(_) => status.set((ok_msg, false)),
            Err(error) => {
                let name = js_sys::Reflect::get(&error, &JsValue::from_str("name"))
                    .ok()
                    .and_then(|value| value.as_string())
                    .unwrap_or_default();
                if name == "NotAllowedError" {
                    status.set(("Clipboard permission was denied. Copy the text manually or allow clipboard access.".to_string(), true));
                } else {
                    status.set(("Could not copy to clipboard. Check that this page is in a secure context and try again.".to_string(), true));
                }
            }
        }
    });
}

fn share_link(title: &str, url: &str, status: RwSignal<(String, bool)>) {
    if !window().is_secure_context() {
        copy_to_clipboard(url.to_string(), status, "Share link copied to clipboard.");
        return;
    }
    let nav = window().navigator();
    if let Ok(share_fn) = js_sys::Reflect::get(&nav, &JsValue::from_str("share"))
        .and_then(|v| v.dyn_into::<js_sys::Function>())
    {
        let data = js_sys::Object::new();
        let _ = js_sys::Reflect::set(
            &data,
            &JsValue::from_str("title"),
            &JsValue::from_str(title),
        );
        let _ = js_sys::Reflect::set(&data, &JsValue::from_str("url"), &JsValue::from_str(url));
        let result = share_fn.call1(&nav, &data);
        let promise = match result.and_then(|value| value.dyn_into::<js_sys::Promise>()) {
            Ok(promise) => promise,
            Err(_) => {
                status.set((
                    "The device share request could not be started.".to_string(),
                    true,
                ));
                return;
            }
        };
        spawn_local(async move {
            match JsFuture::from(promise).await {
                Ok(_) => status.set(("Shared successfully.".to_string(), false)),
                Err(error) => {
                    let name = js_sys::Reflect::get(&error, &JsValue::from_str("name"))
                        .ok()
                        .and_then(|v| v.as_string())
                        .unwrap_or_default();
                    if name == "AbortError" {
                        status.set(("Sharing cancelled.".to_string(), false));
                    } else {
                        let message = js_sys::Reflect::get(&error, &JsValue::from_str("message"))
                            .ok()
                            .and_then(|v| v.as_string())
                            .unwrap_or_else(|| "The device share request failed.".to_string());
                        status.set((message, true));
                    }
                }
            }
        });
        return;
    }
    copy_to_clipboard(url.to_string(), status, "Share link copied to clipboard.");
}

/// Open the current SVG output in FireCraft Web.
///
/// For SVGs that fit within `MAX_SHARE_LINK_BYTES`, opens directly via
/// `#import-svg-b64=...` so it works reliably without relying on `window.opener`
/// or `postMessage`. Larger SVGs use the version-1 `window.postMessage` handshake
/// (`firecraft:ready` → `firecraft:import` → `firecraft:imported`).
///
/// Returns `Ok(true)` if opened via direct hash link, `Ok(false)` if using `postMessage`.
fn open_in_firecraft(
    svg: &str,
    name: &str,
    status: RwSignal<(String, bool)>,
) -> Result<bool, String> {
    const FIRECRAFT_URL: &str = "https://aliasfoxkde.github.io/FireCraft/app/#import=postmessage";
    const FIRECRAFT_ORIGIN: &str = "https://aliasfoxkde.github.io";

    let win = window();
    if let Ok((url, _)) = firecraft_direct_url(svg, name) {
        let target = win.open_with_url_and_target(&url, "_blank").ok().flatten();
        if target.is_none() {
            return Err(
                "Popup blocked — allow popups, or use Copy FireCraft Link / Download SVG."
                    .to_string(),
            );
        }
        return Ok(true);
    }
    if let Some(message) = firecraft_bridge_limit_error(svg.len()) {
        return Err(message);
    }

    type MessageListenerSlot = Rc<RefCell<Option<Closure<dyn Fn(web_sys::MessageEvent)>>>>;

    let svg_owned = svg.to_string();
    let name_owned = name.to_string();
    let target_slot: Rc<RefCell<Option<web_sys::Window>>> = Rc::new(RefCell::new(None));
    let holder: MessageListenerSlot = Rc::new(RefCell::new(None));
    let target_for_cb = target_slot.clone();
    let holder_for_cb = holder.clone();
    let holder_for_timeout = holder.clone();
    let win_for_cb = win.clone();
    let win_for_timeout = win.clone();

    let cb = Closure::<dyn Fn(web_sys::MessageEvent)>::new(move |event: web_sys::MessageEvent| {
        if event.origin() != FIRECRAFT_ORIGIN {
            return;
        }
        let Some(target) = target_for_cb.borrow().clone() else {
            return;
        };
        let target_val: JsValue = target.clone().into();
        let source = js_sys::Reflect::get(&event, &JsValue::from_str("source"))
            .unwrap_or(JsValue::UNDEFINED);
        let matches_source = source == target_val || js_sys::Object::is(&source, &target_val);
        let data = event.data();
        let kind = js_sys::Reflect::get(&data, &JsValue::from_str("type"))
            .ok()
            .and_then(|v| v.as_string())
            .unwrap_or_default();
        if !matches_source {
            if kind.starts_with("firecraft:") {
                web_sys::console::warn_1(
                    &format!("img2svg: ignoring {kind} from mismatched window source").into(),
                );
            }
            return;
        }
        if kind == "firecraft:ready" {
            web_sys::console::log_1(&"img2svg: received firecraft:ready, sending SVG".into());
            let payload = js_sys::Object::new();
            let _ = js_sys::Reflect::set(
                &payload,
                &JsValue::from_str("type"),
                &JsValue::from_str("firecraft:import"),
            );
            let _ = js_sys::Reflect::set(
                &payload,
                &JsValue::from_str("version"),
                &JsValue::from_f64(1.0),
            );
            let _ = js_sys::Reflect::set(
                &payload,
                &JsValue::from_str("name"),
                &JsValue::from_str(&name_owned),
            );
            let _ = js_sys::Reflect::set(
                &payload,
                &JsValue::from_str("data"),
                &JsValue::from_str(&svg_owned),
            );
            if let Err(err) = target.post_message(&payload, FIRECRAFT_ORIGIN) {
                web_sys::console::error_1(&err);
                status.set(("Could not send SVG to FireCraft window.".to_string(), true));
            }
        } else if kind == "firecraft:imported" {
            web_sys::console::log_1(&"img2svg: received firecraft:imported ack".into());
            status.set(("Opened in FireCraft.".to_string(), false));
            if let Some(listener) = holder_for_cb.borrow_mut().take() {
                let _ = win_for_cb.remove_event_listener_with_callback(
                    "message",
                    listener.as_ref().unchecked_ref(),
                );
            }
        }
    });

    // Attach listener BEFORE window.open to avoid any race with a cached FireCraft tab.
    win.add_event_listener_with_callback("message", cb.as_ref().unchecked_ref())
        .map_err(|_| "Could not attach message listener for FireCraft.".to_string())?;
    *holder.borrow_mut() = Some(cb);

    let target = win
        .open_with_url_and_target(FIRECRAFT_URL, "_blank")
        .ok()
        .flatten();
    let Some(target) = target else {
        if let Some(listener) = holder.borrow_mut().take() {
            let _ = win
                .remove_event_listener_with_callback("message", listener.as_ref().unchecked_ref());
        }
        return Err(
            "Popup blocked — allow popups, or use Copy FireCraft Link / Download SVG.".to_string(),
        );
    };
    *target_slot.borrow_mut() = Some(target);

    let cleanup = Closure::once_into_js(move || {
        if let Some(listener) = holder_for_timeout.borrow_mut().take() {
            let _ = win_for_timeout
                .remove_event_listener_with_callback("message", listener.as_ref().unchecked_ref());
        }
    });
    let _ =
        win.set_timeout_with_callback_and_timeout_and_arguments_0(cleanup.unchecked_ref(), 60_000);

    Ok(false)
}

/// `YYYYMMDD_mmss` from the local clock, for export file names.
fn download_stamp() -> String {
    let date = js_sys::Date::new_0();
    format!(
        "{:04}{:02}{:02}_{:02}{:02}",
        date.get_full_year(),
        date.get_month() + 1,
        date.get_date(),
        date.get_minutes(),
        date.get_seconds()
    )
}

fn main() {
    console_error_panic_hook::set_once();
    if web_sys::window().is_some() {
        leptos::mount::mount_to_body(App);
    }
}

async fn potrace_mask(
    bytes: &[u8],
    width: u32,
    height: u32,
    options: &JsValue,
) -> Result<String, String> {
    let function = js_sys::Reflect::get(&js_sys::global(), &JsValue::from_str("potraceMask"))
        .ok()
        .and_then(|value| value.dyn_into::<js_sys::Function>().ok())
        .ok_or_else(|| "Potrace is unavailable.".to_string())?;
    let array = js_sys::Uint8Array::from(bytes);
    let promise = function
        .call4(
            &JsValue::UNDEFINED,
            &array,
            &JsValue::from_f64(width as f64),
            &JsValue::from_f64(height as f64),
            options,
        )
        .map_err(|_| "Potrace could not run.".to_string())?
        .dyn_into::<js_sys::Promise>()
        .map_err(|_| "Potrace could not run.".to_string())?;
    let value = JsFuture::from(promise)
        .await
        .map_err(|_| "Potrace could not run.".to_string())?;
    value
        .as_string()
        .ok_or_else(|| "Potrace returned no SVG.".to_string())
}

/// Layered Potrace pipeline: one binary mask per palette color, matching the
/// original server's output model.
async fn trace_with_potrace(image: RgbaImage, settings: &Settings) -> Result<String, String> {
    let prepared = img2svg_core::preprocess::prepare_layers(image, settings)
        .map_err(|error| error.to_string())?;
    if let Some(gradient) = prepared.gradient.as_ref() {
        return Ok(gradient.to_svg(prepared.width as u32, prepared.height as u32));
    }
    let options = js_sys::Object::new();
    let set = |key: &str, value: &JsValue| {
        let _ = js_sys::Reflect::set(&options, &JsValue::from_str(key), value);
    };
    set("pathonly", &JsValue::FALSE);
    set("extractcolors", &JsValue::FALSE);
    set("posterizelevel", &JsValue::from_f64(1.0));
    set("posterizationalgorithm", &JsValue::from_f64(0.0));
    set(
        "turdsize",
        &JsValue::from_f64(settings.simplify.max(1) as f64),
    );
    set(
        "opttolerance",
        &JsValue::from_f64((settings.smoothing as f64 / 100.0).clamp(0.05, 1.0)),
    );
    set(
        "alphamax",
        &JsValue::from_f64(settings.alphamax.clamp(0.0, 1.334)),
    );
    set(
        "turnpolicy",
        &JsValue::from_f64(settings.turnpolicy.min(6) as f64),
    );
    let mut mask = vec![255u8; prepared.width * prepared.height * 4];
    let mut union = vec![255u8; mask.len()];
    for (index, pixels) in prepared.layers.iter().enumerate() {
        if Some(index) == prepared.background_index {
            continue;
        }
        for pixel in pixels {
            let offset = *pixel as usize * 4;
            union[offset] = 0;
            union[offset + 1] = 0;
            union[offset + 2] = 0;
        }
    }
    let (width, height) = (prepared.width, prepared.height);
    let mut output = String::new();
    for (layer, color) in prepared.palette.iter().enumerate() {
        if Some(layer) == prepared.background_index {
            continue;
        }
        let pixels = &prepared.layers[layer];
        mask.fill(255);
        for pixel in pixels {
            let offset = *pixel as usize * 4;
            mask[offset] = 0;
            mask[offset + 1] = 0;
            mask[offset + 2] = 0;
        }
        // Each layer is smoothed on its own, so neighboring contours drift
        // apart and leave transparent seams. Grow each mask into the other
        // layers only: the silhouette keeps its exact size, and the later
        // layer paints over the earlier one.
        let mut layer_mask = if settings.seam_overlap > 0 {
            grow_within(&mask, &union, width, height, settings.seam_overlap as usize)
        } else {
            mask.clone()
        };
        if settings.connect_lines > 0 {
            let radius = settings.connect_lines as usize;
            layer_mask = erode(
                &grow(&layer_mask, width, height, radius),
                width,
                height,
                radius,
            );
        }
        match settings.line_thickness {
            thickness if thickness > 0 => {
                layer_mask = grow(&layer_mask, width, height, thickness as usize)
            }
            thickness if thickness < 0 => {
                layer_mask = erode(&layer_mask, width, height, (-thickness) as usize)
            }
            _ => {}
        }
        let layer_svg = potrace_mask(
            &layer_mask,
            prepared.width as u32,
            prepared.height as u32,
            &options,
        )
        .await?;
        let matrix = img2svg_core::svg::group_transform(&layer_svg).unwrap_or([
            0.1,
            0.0,
            0.0,
            -0.1,
            0.0,
            prepared.height as f64,
        ]);
        for data in img2svg_core::svg::path_data(&layer_svg) {
            let transformed = img2svg_core::svg::transform_path_data(&data, matrix)
                .map_err(|error| error.to_string())?;
            output.push_str(&format!(
                "<path d=\"{transformed}\" fill=\"#{:02x}{:02x}{:02x}\"/>",
                color[0], color[1], color[2]
            ));
        }
    }
    let layer_sizes: Vec<String> = prepared
        .layers
        .iter()
        .map(|pixels| pixels.len().to_string())
        .collect();
    Ok(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\" data-resolution=\"{resolution}\" data-palette=\"{palette}\" data-layers=\"{layers}\">{output}</svg>",
        w = prepared.width,
        h = prepared.height,
        resolution = settings.resolution,
        palette = prepared.palette.len(),
        layers = layer_sizes.join(",")
    ))
}

/// Entry point used by the tracing worker.
#[wasm_bindgen::prelude::wasm_bindgen]
pub async fn trace_image(
    width: u32,
    height: u32,
    data: &[u8],
    settings_json: &str,
) -> Result<String, JsValue> {
    let settings: Settings = serde_json::from_str(settings_json)
        .map_err(|error| JsValue::from_str(&error.to_string()))?;
    let image = RgbaImage::new(width as usize, height as usize, data.to_vec())
        .map_err(|error| JsValue::from_str(&error.to_string()))?;
    let svg = if settings.tracer == img2svg_core::settings::Tracer::Potrace {
        match trace_with_potrace(image.clone(), &settings).await {
            Ok(svg) => {
                web_sys::console::log_1(&"img2svg: traced with potrace".into());
                svg
            }
            Err(error) => {
                web_sys::console::warn_1(&format!("img2svg: potrace failed: {error}").into());
                web_sys::console::log_1(&"img2svg: traced with vtracer".into());
                img2svg_core::vectorize(image.clone(), &settings)
                    .map(|traced| traced.svg)
                    .map_err(|error| JsValue::from_str(&error.to_string()))?
            }
        }
    } else {
        web_sys::console::log_1(&"img2svg: traced with vtracer".into());
        img2svg_core::vectorize(image.clone(), &settings)
            .map(|traced| traced.svg)
            .map_err(|error| JsValue::from_str(&error.to_string()))?
    };
    let svg = img2svg_core::svg::clean_paths(
        &img2svg_core::svg::limit_fills(&svg, settings.quantize_k as usize),
        0.0,
        0,
    );
    let svg = if settings.region_gradients
        && !svg.contains("<linearGradient")
        && !svg.contains("<radialGradient")
    {
        img2svg_core::gradient::apply_region_gradients(&svg, &image)
    } else {
        svg
    };
    Ok(svg)
}
