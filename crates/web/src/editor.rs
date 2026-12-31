use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use leptos::html;
use leptos::prelude::*;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};

fn canvas_ctx(canvas: &web_sys::HtmlCanvasElement) -> Option<web_sys::CanvasRenderingContext2d> {
    canvas
        .get_context("2d")
        .ok()
        .flatten()
        .and_then(|c| c.dyn_into::<web_sys::CanvasRenderingContext2d>().ok())
}

fn pointer_to_canvas(
    event: &web_sys::PointerEvent,
    canvas: &web_sys::HtmlCanvasElement,
) -> (f64, f64) {
    let rect = canvas.get_bounding_client_rect();
    let w = rect.width().max(1.0);
    let h = rect.height().max(1.0);
    let x = ((event.client_x() as f64 - rect.left()) / w * canvas.width() as f64)
        .clamp(0.0, canvas.width() as f64);
    let y = ((event.client_y() as f64 - rect.top()) / h * canvas.height() as f64)
        .clamp(0.0, canvas.height() as f64);
    (x, y)
}

fn snapshot(canvas: &web_sys::HtmlCanvasElement) -> Option<web_sys::ImageData> {
    let ctx = canvas_ctx(canvas)?;
    let (w, h) = (canvas.width(), canvas.height());
    if w == 0 || h == 0 {
        return None;
    }
    ctx.get_image_data(0.0, 0.0, w as f64, h as f64).ok()
}

fn push_undo(
    undo: &Rc<RefCell<Vec<web_sys::ImageData>>>,
    redo: &Rc<RefCell<Vec<web_sys::ImageData>>>,
    canvas: &web_sys::HtmlCanvasElement,
) {
    if let Some(data) = snapshot(canvas) {
        let mut stack = undo.borrow_mut();
        if stack.len() >= 15 {
            stack.remove(0);
        }
        stack.push(data);
        redo.borrow_mut().clear();
    }
}

fn parse_hex_rgb(hex: &str) -> (u8, u8, u8) {
    let clean = hex.trim().trim_start_matches('#');
    if clean.len() == 6 {
        let r = u8::from_str_radix(&clean[0..2], 16).unwrap_or(255);
        let g = u8::from_str_radix(&clean[2..4], 16).unwrap_or(255);
        let b = u8::from_str_radix(&clean[4..6], 16).unwrap_or(255);
        (r, g, b)
    } else {
        (255, 255, 255)
    }
}

fn flood_fill(
    pixels: &mut [u8],
    width: usize,
    height: usize,
    seed: (usize, usize),
    tolerance: i32,
    replacement: [u8; 4],
) {
    let (sx, sy) = (seed.0.min(width - 1), seed.1.min(height - 1));
    let seed_off = (sy * width + sx) * 4;
    let target = [
        pixels[seed_off],
        pixels[seed_off + 1],
        pixels[seed_off + 2],
        pixels[seed_off + 3],
    ];
    let max_delta = tolerance * 3;
    let mut visited = vec![false; width * height];
    let mut queue = VecDeque::new();
    let start = sy * width + sx;
    visited[start] = true;
    queue.push_back(start);

    while let Some(idx) = queue.pop_front() {
        let off = idx * 4;
        let dr = (pixels[off] as i32 - target[0] as i32).abs();
        let dg = (pixels[off + 1] as i32 - target[1] as i32).abs();
        let db = (pixels[off + 2] as i32 - target[2] as i32).abs();
        let da = (pixels[off + 3] as i32 - target[3] as i32).abs();
        if dr + dg + db + da > max_delta {
            continue;
        }
        pixels[off] = replacement[0];
        pixels[off + 1] = replacement[1];
        pixels[off + 2] = replacement[2];
        pixels[off + 3] = replacement[3];

        let x = idx % width;
        let y = idx / width;
        if x > 0 && !visited[idx - 1] {
            visited[idx - 1] = true;
            queue.push_back(idx - 1);
        }
        if x + 1 < width && !visited[idx + 1] {
            visited[idx + 1] = true;
            queue.push_back(idx + 1);
        }
        if y > 0 && !visited[idx - width] {
            visited[idx - width] = true;
            queue.push_back(idx - width);
        }
        if y + 1 < height && !visited[idx + width] {
            visited[idx + width] = true;
            queue.push_back(idx + width);
        }
    }
}

struct TextStyle<'a> {
    text: &'a str,
    font: &'a str,
    size: u32,
    bold: bool,
    italic: bool,
    spacing: i32,
    angle_deg: i32,
    explode_outline: bool,
    stroke_width: u32,
    color_hex: &'a str,
    opacity: f64,
}

fn draw_text_stamp(ctx: &web_sys::CanvasRenderingContext2d, x: f64, y: f64, style: &TextStyle<'_>) {
    if style.text.is_empty() {
        return;
    }
    let (r, g, b) = parse_hex_rgb(style.color_hex);
    let color = format!("rgba({r},{g},{b},{:.3})", style.opacity.clamp(0.05, 1.0));
    let font_decl = format!(
        "{}{} {}px \"{}\", sans-serif",
        if style.italic { "italic " } else { "" },
        if style.bold { "700" } else { "400" },
        style.size,
        style.font
    );
    ctx.save();
    let _ = ctx.set_global_composite_operation("source-over");
    ctx.set_global_alpha(1.0);
    ctx.set_font(&font_decl);
    ctx.set_text_align("left");
    ctx.set_text_baseline("middle");
    ctx.set_fill_style_str(&color);
    ctx.set_stroke_style_str(&color);
    ctx.set_line_join("round");
    ctx.set_line_width(style.stroke_width.max(1) as f64);

    let _ = ctx.translate(x, y);
    if style.angle_deg != 0 {
        let _ = ctx.rotate((style.angle_deg as f64).to_radians());
    }

    // Character-by-character spacing ("explode" / tracking) works consistently across all browsers.
    let chars: Vec<char> = style.text.chars().collect();
    let mut total_w = 0.0f64;
    let mut widths = Vec::with_capacity(chars.len());
    for (i, ch) in chars.iter().enumerate() {
        let s = ch.to_string();
        let w = ctx
            .measure_text(&s)
            .map(|m| m.width())
            .unwrap_or(style.size as f64 * 0.5);
        widths.push(w);
        total_w += w;
        if i + 1 < chars.len() {
            total_w += style.spacing as f64;
        }
    }
    let mut cur_x = -total_w / 2.0;
    for (i, ch) in chars.iter().enumerate() {
        let s = ch.to_string();
        if style.explode_outline {
            let _ = ctx.stroke_text(&s, cur_x, 0.0);
        } else {
            let _ = ctx.fill_text(&s, cur_x, 0.0);
        }
        cur_x += widths[i] + style.spacing as f64;
    }
    ctx.restore();
}

struct BrushStyle<'a> {
    radius: f64,
    feather: u8,
    opacity: f64,
    eraser: bool,
    color_hex: &'a str,
}

fn stamp_dab(ctx: &web_sys::CanvasRenderingContext2d, x: f64, y: f64, brush: &BrushStyle<'_>) {
    let (r, g, b) = if brush.eraser {
        (0, 0, 0)
    } else {
        parse_hex_rgb(brush.color_hex)
    };
    let op = if brush.eraser {
        "destination-out"
    } else {
        "source-over"
    };
    let _ = ctx.set_global_composite_operation(op);
    ctx.set_global_alpha(1.0);
    let opacity = brush.opacity;
    if brush.feather == 0 {
        ctx.set_fill_style_str(&format!("rgba({r},{g},{b},{opacity:.3})"));
        ctx.begin_path();
        let _ = ctx.arc(x, y, brush.radius, 0.0, std::f64::consts::TAU);
        ctx.fill();
    } else {
        let inner = (1.0 - brush.feather as f64 / 100.0).clamp(0.0, 0.98) * brush.radius;
        if let Ok(grad) = ctx.create_radial_gradient(x, y, inner, x, y, brush.radius) {
            let _ = grad.add_color_stop(0.0, &format!("rgba({r},{g},{b},{opacity:.3})"));
            let _ = grad.add_color_stop(1.0, &format!("rgba({r},{g},{b},0)"));
            ctx.set_fill_style_canvas_gradient(&grad);
            ctx.begin_path();
            let _ = ctx.arc(x, y, brush.radius, 0.0, std::f64::consts::TAU);
            ctx.fill();
        }
    }
}

fn stamp_segment(
    ctx: &web_sys::CanvasRenderingContext2d,
    from: (f64, f64),
    to: (f64, f64),
    brush: &BrushStyle<'_>,
) {
    let (x0, y0) = from;
    let (x1, y1) = to;
    let dist = ((x1 - x0).powi(2) + (y1 - y0).powi(2)).sqrt();
    let step = (brush.radius * 0.25).max(1.5);
    let steps = (dist / step).ceil().max(1.0) as usize;
    for i in 0..=steps {
        let t = i as f64 / steps as f64;
        stamp_dab(ctx, x0 + (x1 - x0) * t, y0 + (y1 - y0) * t, brush);
    }
}

fn draw_image_from_url(
    url: &str,
    canvas: web_sys::HtmlCanvasElement,
    dims: RwSignal<(u32, u32)>,
    undo: Rc<RefCell<Vec<web_sys::ImageData>>>,
    redo: Rc<RefCell<Vec<web_sys::ImageData>>>,
) {
    let Ok(img) = web_sys::HtmlImageElement::new() else {
        return;
    };
    let img_clone = img.clone();
    let onload = Closure::once_into_js(move || {
        let nw = img_clone.natural_width().max(1);
        let nh = img_clone.natural_height().max(1);
        let longest = nw.max(nh);
        let scale = if longest > 1400 {
            1400.0 / longest as f64
        } else {
            1.0
        };
        let cw = ((nw as f64 * scale).round() as u32).max(1);
        let ch = ((nh as f64 * scale).round() as u32).max(1);
        canvas.set_width(cw);
        canvas.set_height(ch);
        if let Some(ctx) = canvas_ctx(&canvas) {
            ctx.set_global_alpha(1.0);
            let _ = ctx.set_global_composite_operation("source-over");
            ctx.clear_rect(0.0, 0.0, cw as f64, ch as f64);
            let _ = ctx.draw_image_with_html_image_element_and_dw_and_dh(
                &img_clone, 0.0, 0.0, cw as f64, ch as f64,
            );
        }
        undo.borrow_mut().clear();
        redo.borrow_mut().clear();
        dims.set((cw, ch));
    });
    img.set_onload(Some(onload.unchecked_ref()));
    img.set_src(url);
}

#[component]
pub fn InputEditorModal(
    open: RwSignal<bool>,
    source_url: RwSignal<Option<String>>,
    bg: RwSignal<String>,
    on_apply: Callback<(web_sys::Blob, String)>,
) -> impl IntoView {
    let editor_bg_color = RwSignal::new("#ffffff".to_string());
    let canvas_ref = NodeRef::<html::Canvas>::new();
    let tool = RwSignal::new("eraser".to_string());
    let brush_size = RwSignal::new(24u32);
    let brush_feather = RwSignal::new(25u8);
    let brush_opacity = RwSignal::new(100u8);
    let brush_color = RwSignal::new("#ffffff".to_string());
    let tolerance = RwSignal::new(32u8);
    let text_value = RwSignal::new("img2svg".to_string());
    let text_font = RwSignal::new("Plus Jakarta Sans".to_string());
    let text_size = RwSignal::new(56u32);
    let text_bold = RwSignal::new(true);
    let text_italic = RwSignal::new(false);
    let text_spacing = RwSignal::new(0i32);
    let text_angle = RwSignal::new(0i32);
    let text_outline = RwSignal::new(false);
    let text_stroke = RwSignal::new(3u32);
    let dims = RwSignal::new((0u32, 0u32));
    let cursor_pos: RwSignal<Option<(u32, u32)>> = RwSignal::new(None);
    let hover_rgba: RwSignal<Option<[u8; 4]>> = RwSignal::new(None);
    let crop_rect: RwSignal<Option<(f64, f64, f64, f64)>> = RwSignal::new(None);
    let dragging = RwSignal::new(false);
    let drag_start = RwSignal::new((0.0f64, 0.0f64));
    let last_pt = RwSignal::new((0.0f64, 0.0f64));
    let undo: Rc<RefCell<Vec<web_sys::ImageData>>> = Rc::new(RefCell::new(Vec::new()));
    let redo: Rc<RefCell<Vec<web_sys::ImageData>>> = Rc::new(RefCell::new(Vec::new()));
    let undo_count = RwSignal::new(0usize);
    let redo_count = RwSignal::new(0usize);

    let sync_counts = {
        let u = undo.clone();
        let r = redo.clone();
        move || {
            undo_count.set(u.borrow().len());
            redo_count.set(r.borrow().len());
        }
    };

    let do_undo = {
        let u = undo.clone();
        let r = redo.clone();
        let sync = sync_counts.clone();
        move || {
            let Some(canvas) = canvas_ref.get() else {
                return;
            };
            let Some(prev) = u.borrow_mut().pop() else {
                return;
            };
            if let Some(curr) = snapshot(&canvas) {
                r.borrow_mut().push(curr);
            }
            canvas.set_width(prev.width());
            canvas.set_height(prev.height());
            if let Some(ctx) = canvas_ctx(&canvas) {
                let _ = ctx.put_image_data(&prev, 0.0, 0.0);
            }
            dims.set((prev.width(), prev.height()));
            crop_rect.set(None);
            sync();
        }
    };

    let do_redo = {
        let u = undo.clone();
        let r = redo.clone();
        let sync = sync_counts.clone();
        move || {
            let Some(canvas) = canvas_ref.get() else {
                return;
            };
            let Some(next) = r.borrow_mut().pop() else {
                return;
            };
            if let Some(curr) = snapshot(&canvas) {
                u.borrow_mut().push(curr);
            }
            canvas.set_width(next.width());
            canvas.set_height(next.height());
            if let Some(ctx) = canvas_ctx(&canvas) {
                let _ = ctx.put_image_data(&next, 0.0, 0.0);
            }
            dims.set((next.width(), next.height()));
            crop_rect.set(None);
            sync();
        }
    };

    let undo_for_effect = undo.clone();
    let redo_for_effect = redo.clone();
    Effect::new(move |_| {
        if open.get() {
            crop_rect.set(None);
            undo_count.set(0);
            redo_count.set(0);
            cursor_pos.set(None);
            hover_rgba.set(None);
            if let (Some(url), Some(canvas)) = (source_url.get_untracked(), canvas_ref.get()) {
                draw_image_from_url(
                    &url,
                    canvas,
                    dims,
                    undo_for_effect.clone(),
                    redo_for_effect.clone(),
                );
            }
        }
    });

    // Global Ctrl+Z / Ctrl+Y / Ctrl+Shift+Z / Escape while editor is open.
    let undo_for_key = do_undo.clone();
    let redo_for_key = do_redo.clone();
    let key_cb =
        Closure::<dyn Fn(web_sys::KeyboardEvent)>::new(move |e: web_sys::KeyboardEvent| {
            if !open.get_untracked() {
                return;
            }
            let key = e.key();
            if e.target()
                .and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok())
                .is_some_and(|el| el.type_() == "text")
            {
                return;
            }
            if key == "Escape" {
                if crop_rect.get_untracked().is_some() {
                    crop_rect.set(None);
                    dragging.set(false);
                } else {
                    open.set(false);
                }
                return;
            }
            let mod_key = e.ctrl_key() || e.meta_key();
            if !mod_key {
                return;
            }
            if key.eq_ignore_ascii_case("z") {
                e.prevent_default();
                if e.shift_key() {
                    redo_for_key();
                } else {
                    undo_for_key();
                }
            } else if key.eq_ignore_ascii_case("y") {
                e.prevent_default();
                redo_for_key();
            }
        });
    if let Some(win) = web_sys::window() {
        let _ = win.add_event_listener_with_callback("keydown", key_cb.as_ref().unchecked_ref());
    }
    key_cb.forget();

    let undo_for_down = undo.clone();
    let redo_for_down = redo.clone();
    let sync_down = sync_counts.clone();
    let on_pointer_down = move |event: web_sys::PointerEvent| {
        let Some(canvas) = canvas_ref.get() else {
            return;
        };
        event.prevent_default();
        let (x, y) = pointer_to_canvas(&event, &canvas);
        let active = tool.get_untracked();

        if active == "text" {
            let txt = text_value.get_untracked();
            if txt.trim().is_empty() {
                return;
            }
            if let Some(ctx) = canvas_ctx(&canvas) {
                push_undo(&undo_for_down, &redo_for_down, &canvas);
                sync_down();
                let font = text_font.get_untracked();
                let color = brush_color.get_untracked();
                let style = TextStyle {
                    text: &txt,
                    font: &font,
                    size: text_size.get_untracked().clamp(8, 320),
                    bold: text_bold.get_untracked(),
                    italic: text_italic.get_untracked(),
                    spacing: text_spacing.get_untracked(),
                    angle_deg: text_angle.get_untracked(),
                    explode_outline: text_outline.get_untracked(),
                    stroke_width: text_stroke.get_untracked().clamp(1, 20),
                    color_hex: &color,
                    opacity: (brush_opacity.get_untracked() as f64 / 100.0).clamp(0.05, 1.0),
                };
                draw_text_stamp(&ctx, x, y, &style);
            }
            return;
        }

        if active == "eyedropper" {
            if let Some(ctx) = canvas_ctx(&canvas) {
                let (px, py) = (
                    (x.floor() as u32).min(canvas.width().saturating_sub(1)),
                    (y.floor() as u32).min(canvas.height().saturating_sub(1)),
                );
                if let Ok(sample) = ctx.get_image_data(px as f64, py as f64, 1.0, 1.0) {
                    let d = sample.data();
                    brush_color.set(format!("#{:02x}{:02x}{:02x}", d[0], d[1], d[2]));
                    tool.set("brush".to_string());
                }
            }
            return;
        }

        if active == "magic_eraser" || active == "bucket" {
            let (w, h) = (canvas.width(), canvas.height());
            let Some(ctx) = canvas_ctx(&canvas) else {
                return;
            };
            let Ok(data) = ctx.get_image_data(0.0, 0.0, w as f64, h as f64) else {
                return;
            };
            push_undo(&undo_for_down, &redo_for_down, &canvas);
            sync_down();
            let mut pixels = data.data().to_vec();
            let replacement = if active == "magic_eraser" {
                [0, 0, 0, 0]
            } else {
                let (r, g, b) = parse_hex_rgb(&brush_color.get_untracked());
                let a = (brush_opacity.get_untracked() as f32 / 100.0 * 255.0).round() as u8;
                [r, g, b, a]
            };
            flood_fill(
                &mut pixels,
                w as usize,
                h as usize,
                (x.floor() as usize, y.floor() as usize),
                tolerance.get_untracked() as i32,
                replacement,
            );
            if let Ok(updated) = web_sys::ImageData::new_with_u8_clamped_array_and_sh(
                wasm_bindgen::Clamped(&pixels),
                w,
                h,
            ) {
                let _ = ctx.put_image_data(&updated, 0.0, 0.0);
            }
            return;
        }

        dragging.set(true);
        let _ = canvas.set_pointer_capture(event.pointer_id());
        drag_start.set((x, y));
        last_pt.set((x, y));

        if active == "crop" {
            crop_rect.set(Some((x, y, x, y)));
            return;
        }
        push_undo(&undo_for_down, &redo_for_down, &canvas);
        sync_down();
        if let Some(ctx) = canvas_ctx(&canvas) {
            let color = brush_color.get_untracked();
            let brush = BrushStyle {
                radius: (brush_size.get_untracked() as f64 / 2.0).max(1.0),
                feather: brush_feather.get_untracked(),
                opacity: (brush_opacity.get_untracked() as f64 / 100.0).clamp(0.05, 1.0),
                eraser: active == "eraser",
                color_hex: &color,
            };
            stamp_dab(&ctx, x, y, &brush);
        }
    };

    let on_pointer_move = move |event: web_sys::PointerEvent| {
        let Some(canvas) = canvas_ref.get() else {
            return;
        };
        let (x, y) = pointer_to_canvas(&event, &canvas);
        let (px, py) = (
            (x.floor() as u32).min(canvas.width().saturating_sub(1)),
            (y.floor() as u32).min(canvas.height().saturating_sub(1)),
        );
        cursor_pos.set(Some((px, py)));
        if let Some(ctx) = canvas_ctx(&canvas) {
            if let Ok(sample) = ctx.get_image_data(px as f64, py as f64, 1.0, 1.0) {
                let d = sample.data();
                hover_rgba.set(Some([d[0], d[1], d[2], d[3]]));
            }
        }

        if !dragging.get_untracked() {
            return;
        }
        let active = tool.get_untracked();
        if active == "crop" {
            let (sx, sy) = drag_start.get_untracked();
            crop_rect.set(Some((sx.min(x), sy.min(y), sx.max(x), sy.max(y))));
            return;
        }
        let (lx, ly) = last_pt.get_untracked();
        if let Some(ctx) = canvas_ctx(&canvas) {
            let color = brush_color.get_untracked();
            let brush = BrushStyle {
                radius: (brush_size.get_untracked() as f64 / 2.0).max(1.0),
                feather: brush_feather.get_untracked(),
                opacity: (brush_opacity.get_untracked() as f64 / 100.0).clamp(0.05, 1.0),
                eraser: active == "eraser",
                color_hex: &color,
            };
            stamp_segment(&ctx, (lx, ly), (x, y), &brush);
        }
        last_pt.set((x, y));
    };

    let stop_drag = move |event: web_sys::PointerEvent| {
        if dragging.get_untracked() {
            dragging.set(false);
            if let Some(canvas) = canvas_ref.get() {
                let _ = canvas.release_pointer_capture(event.pointer_id());
                if let Some(ctx) = canvas_ctx(&canvas) {
                    let _ = ctx.set_global_composite_operation("source-over");
                    ctx.set_global_alpha(1.0);
                }
            }
        }
    };

    let undo_for_crop = undo.clone();
    let redo_for_crop = redo.clone();
    let sync_crop = sync_counts.clone();
    let apply_crop = move |_| {
        let Some((x0, y0, x1, y1)) = crop_rect.get_untracked() else {
            return;
        };
        let Some(canvas) = canvas_ref.get() else {
            return;
        };
        let (cx, cy) = (x0.round() as u32, y0.round() as u32);
        let cw = (x1 - x0).round() as u32;
        let ch = (y1 - y0).round() as u32;
        if cw < 8 || ch < 8 {
            crop_rect.set(None);
            return;
        }
        let Some(ctx) = canvas_ctx(&canvas) else {
            return;
        };
        let Ok(region) = ctx.get_image_data(cx as f64, cy as f64, cw as f64, ch as f64) else {
            return;
        };
        push_undo(&undo_for_crop, &redo_for_crop, &canvas);
        sync_crop();
        canvas.set_width(cw);
        canvas.set_height(ch);
        if let Some(next_ctx) = canvas_ctx(&canvas) {
            let _ = next_ctx.put_image_data(&region, 0.0, 0.0);
        }
        dims.set((cw, ch));
        crop_rect.set(None);
    };

    let undo_for_trim = undo.clone();
    let redo_for_trim = redo.clone();
    let sync_trim = sync_counts.clone();
    let trim_transparent = move |_| {
        let Some(canvas) = canvas_ref.get() else {
            return;
        };
        let Some(ctx) = canvas_ctx(&canvas) else {
            return;
        };
        let (w, h) = (canvas.width(), canvas.height());
        let Ok(data) = ctx.get_image_data(0.0, 0.0, w as f64, h as f64) else {
            return;
        };
        let pixels = data.data();
        let (mut min_x, mut min_y, mut max_x, mut max_y) = (w, h, 0u32, 0u32);
        let mut found = false;
        for y in 0..h {
            for x in 0..w {
                let a = pixels[((y * w + x) * 4 + 3) as usize];
                if a >= 8 {
                    min_x = min_x.min(x);
                    min_y = min_y.min(y);
                    max_x = max_x.max(x);
                    max_y = max_y.max(y);
                    found = true;
                }
            }
        }
        if !found || (min_x == 0 && min_y == 0 && max_x + 1 == w && max_y + 1 == h) {
            return;
        }
        let cw = max_x - min_x + 1;
        let ch = max_y - min_y + 1;
        let Ok(region) = ctx.get_image_data(min_x as f64, min_y as f64, cw as f64, ch as f64)
        else {
            return;
        };
        push_undo(&undo_for_trim, &redo_for_trim, &canvas);
        sync_trim();
        canvas.set_width(cw);
        canvas.set_height(ch);
        if let Some(next_ctx) = canvas_ctx(&canvas) {
            let _ = next_ctx.put_image_data(&region, 0.0, 0.0);
        }
        dims.set((cw, ch));
        crop_rect.set(None);
    };

    let undo_for_rot = undo.clone();
    let redo_for_rot = redo.clone();
    let sync_rot = sync_counts.clone();
    let rotate_cw = move |_| {
        let Some(canvas) = canvas_ref.get() else {
            return;
        };
        let Some(data) = snapshot(&canvas) else {
            return;
        };
        let (w, h) = (canvas.width(), canvas.height());
        let Ok(tmp) = web_sys::window()
            .and_then(|win| win.document())
            .ok_or(())
            .and_then(|doc| doc.create_element("canvas").map_err(|_| ()))
            .and_then(|el| el.dyn_into::<web_sys::HtmlCanvasElement>().map_err(|_| ()))
        else {
            return;
        };
        tmp.set_width(w);
        tmp.set_height(h);
        if let Some(tctx) = canvas_ctx(&tmp) {
            let _ = tctx.put_image_data(&data, 0.0, 0.0);
        }
        push_undo(&undo_for_rot, &redo_for_rot, &canvas);
        sync_rot();
        canvas.set_width(h);
        canvas.set_height(w);
        if let Some(ctx) = canvas_ctx(&canvas) {
            ctx.save();
            let _ = ctx.translate(h as f64, 0.0);
            let _ = ctx.rotate(std::f64::consts::FRAC_PI_2);
            let _ = ctx.draw_image_with_html_canvas_element(&tmp, 0.0, 0.0);
            ctx.restore();
        }
        dims.set((h, w));
        crop_rect.set(None);
    };

    let undo_for_flip = undo.clone();
    let redo_for_flip = redo.clone();
    let sync_flip = sync_counts.clone();
    let do_flip = move |horizontal: bool| {
        let Some(canvas) = canvas_ref.get() else {
            return;
        };
        let Some(data) = snapshot(&canvas) else {
            return;
        };
        let (w, h) = (canvas.width(), canvas.height());
        let Ok(tmp) = web_sys::window()
            .and_then(|win| win.document())
            .ok_or(())
            .and_then(|doc| doc.create_element("canvas").map_err(|_| ()))
            .and_then(|el| el.dyn_into::<web_sys::HtmlCanvasElement>().map_err(|_| ()))
        else {
            return;
        };
        tmp.set_width(w);
        tmp.set_height(h);
        if let Some(tctx) = canvas_ctx(&tmp) {
            let _ = tctx.put_image_data(&data, 0.0, 0.0);
        }
        push_undo(&undo_for_flip, &redo_for_flip, &canvas);
        sync_flip();
        if let Some(ctx) = canvas_ctx(&canvas) {
            ctx.clear_rect(0.0, 0.0, w as f64, h as f64);
            ctx.save();
            if horizontal {
                let _ = ctx.translate(w as f64, 0.0);
                let _ = ctx.scale(-1.0, 1.0);
            } else {
                let _ = ctx.translate(0.0, h as f64);
                let _ = ctx.scale(1.0, -1.0);
            }
            let _ = ctx.draw_image_with_html_canvas_element(&tmp, 0.0, 0.0);
            ctx.restore();
        }
        crop_rect.set(None);
    };
    let do_flip_v = do_flip.clone();

    let undo_for_inv = undo.clone();
    let redo_for_inv = redo.clone();
    let sync_inv = sync_counts.clone();
    let invert_pixels = move |_| {
        let Some(canvas) = canvas_ref.get() else {
            return;
        };
        let Some(ctx) = canvas_ctx(&canvas) else {
            return;
        };
        let (w, h) = (canvas.width(), canvas.height());
        let Ok(data) = ctx.get_image_data(0.0, 0.0, w as f64, h as f64) else {
            return;
        };
        push_undo(&undo_for_inv, &redo_for_inv, &canvas);
        sync_inv();
        let mut pixels = data.data().to_vec();
        for chunk in pixels.as_chunks_mut::<4>().0 {
            chunk[0] = 255 - chunk[0];
            chunk[1] = 255 - chunk[1];
            chunk[2] = 255 - chunk[2];
        }
        if let Ok(updated) = web_sys::ImageData::new_with_u8_clamped_array_and_sh(
            wasm_bindgen::Clamped(&pixels),
            w,
            h,
        ) {
            let _ = ctx.put_image_data(&updated, 0.0, 0.0);
        }
    };

    let undo_for_reset = undo.clone();
    let redo_for_reset = redo.clone();
    let reset_image = move |_| {
        crop_rect.set(None);
        undo_count.set(0);
        redo_count.set(0);
        if let (Some(url), Some(canvas)) = (source_url.get_untracked(), canvas_ref.get()) {
            draw_image_from_url(
                &url,
                canvas,
                dims,
                undo_for_reset.clone(),
                redo_for_reset.clone(),
            );
        }
    };

    let apply_edit = move |_| {
        let Some(canvas) = canvas_ref.get() else {
            return;
        };
        let cb = Closure::once_into_js(move |blob: JsValue| {
            if let Ok(blob) = blob.dyn_into::<web_sys::Blob>() {
                if let Ok(url) = web_sys::Url::create_object_url_with_blob(&blob) {
                    on_apply.run((blob, url));
                    open.set(false);
                }
            }
        });
        let _ = canvas.to_blob_with_type(cb.unchecked_ref(), "image/png");
    };

    let is_fill_tool = move || matches!(tool.get().as_str(), "magic_eraser" | "bucket");
    let is_brush_tool = move || matches!(tool.get().as_str(), "eraser" | "brush");

    view! {
        <div class="preview-modal-backdrop editor-backdrop" class:open=move || open.get()
            on:click=move |_| open.set(false)>
            <div class="preview-modal editor-modal" role="dialog" aria-modal="true" aria-label="Edit input image"
                on:click=move |event: web_sys::MouseEvent| event.stop_propagation()>
                <div class="preview-modal-head">
                    <div class="preview-modal-title">
                        <strong>"Edit Input Image"</strong>
                        <span class="preview-modal-meta">"Ctrl+Z undo · Ctrl+Y redo · Esc close"</span>
                    </div>
                    <div class="preview-modal-actions">
                        <button class="preset" class:active=move || bg.get() == "checker" type="button"
                            on:click=move |_| bg.set("checker".to_string())>"Transparent"</button>
                        <button class="preset" class:active=move || bg.get() == "light" type="button"
                            on:click=move |_| bg.set("light".to_string())>"Light"</button>
                        <button class="preset" class:active=move || bg.get() == "dark" type="button"
                            on:click=move |_| bg.set("dark".to_string())>"Dark"</button>
                        <label class="editor-bg-picker">"Custom"
                            <input type="color" aria-label="Custom editor background color"
                                prop:value=move || editor_bg_color.get()
                                on:input=move |event| {
                                    if let Some(input) = web_sys::Event::target(&event).and_then(|target| target.dyn_into::<web_sys::HtmlInputElement>().ok()) {
                                        editor_bg_color.set(input.value());
                                        bg.set("custom".to_string());
                                    }
                                }/>
                        </label>
                        <button class="preset" type="button" title="Undo (Ctrl+Z)" disabled=move || undo_count.get() == 0 on:click=move |_| do_undo()>"Undo"</button>
                        <button class="preset" type="button" title="Redo (Ctrl+Y)" disabled=move || redo_count.get() == 0 on:click=move |_| do_redo()>"Redo"</button>
                        <button class="preset" type="button" on:click=reset_image>"Reset"</button>
                        <button class="btn primary" type="button" on:click=apply_edit>"Apply to Source"</button>
                        <button class="history-close editor-close" type="button" aria-label="Close editor" title="Close editor" on:click=move |_| open.set(false)>"×"</button>
                    </div>
                </div>
                <div class="editor-toolbar">
                    <div class="editor-group">
                        <button class="preset" class:active=move || tool.get() == "eraser" type="button"
                            on:click=move |_| { tool.set("eraser".to_string()); crop_rect.set(None); }>"Eraser"</button>
                        <button class="preset" class:active=move || tool.get() == "magic_eraser" type="button"
                            on:click=move |_| { tool.set("magic_eraser".to_string()); crop_rect.set(None); }>"Magic Eraser"</button>
                        <button class="preset" class:active=move || tool.get() == "brush" type="button"
                            on:click=move |_| { tool.set("brush".to_string()); crop_rect.set(None); }>"Brush"</button>
                        <button class="preset" class:active=move || tool.get() == "bucket" type="button"
                            on:click=move |_| { tool.set("bucket".to_string()); crop_rect.set(None); }>"Bucket"</button>
                        <button class="preset" class:active=move || tool.get() == "eyedropper" type="button"
                            on:click=move |_| { tool.set("eyedropper".to_string()); crop_rect.set(None); }>"Pick"</button>
                        <button class="preset" class:active=move || tool.get() == "crop" type="button"
                            on:click=move |_| tool.set("crop".to_string())>"Crop"</button>
                        <button class="preset" class:active=move || tool.get() == "text" type="button"
                            on:click=move |_| { tool.set("text".to_string()); crop_rect.set(None); }>"Text"</button>
                        <button class="preset active" type="button"
                            class:hidden=move || crop_rect.get().is_none()
                            on:click=apply_crop>"Apply Crop"</button>
                        <button class="preset" type="button"
                            class:hidden=move || crop_rect.get().is_none()
                            on:click=move |_| { crop_rect.set(None); dragging.set(false); }>"Cancel Crop"</button>
                    </div>
                    <div class="editor-group" class:hidden=move || !is_brush_tool()>
                        <label class="editor-label" for="editorBrushSize">{move || format!("Size {}px", brush_size.get())}</label>
                        <input id="editorBrushSize" class="editor-range" type="range" min="4" max="120" step="2"
                            prop:value=move || brush_size.get().to_string()
                            on:input=move |event| {
                                if let Some(input) = web_sys::Event::target(&event).and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok()) {
                                    if let Ok(v) = input.value().parse::<u32>() {
                                        brush_size.set(v.clamp(4, 120));
                                    }
                                }
                            }/>
                        <label class="editor-label" for="editorFeather">{move || format!("Feather {}%", brush_feather.get())}</label>
                        <input id="editorFeather" class="editor-range" type="range" min="0" max="100" step="5"
                            prop:value=move || brush_feather.get().to_string()
                            on:input=move |event| {
                                if let Some(input) = web_sys::Event::target(&event).and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok()) {
                                    if let Ok(v) = input.value().parse::<u8>() {
                                        brush_feather.set(v.min(100));
                                    }
                                }
                            }/>
                    </div>
                    <div class="editor-group" class:hidden=move || !is_fill_tool()>
                        <label class="editor-label" for="editorTol">{move || format!("Tolerance {}", tolerance.get())}</label>
                        <input id="editorTol" class="editor-range" type="range" min="0" max="120" step="2"
                            prop:value=move || tolerance.get().to_string()
                            on:input=move |event| {
                                if let Some(input) = web_sys::Event::target(&event).and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok()) {
                                    if let Ok(v) = input.value().parse::<u8>() {
                                        tolerance.set(v.min(120));
                                    }
                                }
                            }/>
                    </div>
                    <div class="editor-group" class:hidden=move || tool.get() != "text">
                        <input class="editor-text-input" type="text" placeholder="Type text, then click canvas…"
                            prop:value=move || text_value.get()
                            on:input=move |event| {
                                if let Some(input) = web_sys::Event::target(&event).and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok()) {
                                    text_value.set(input.value());
                                }
                            }/>
                        <select class="editor-select" aria-label="Text font" prop:value=move || text_font.get()
                            on:change=move |event| {
                                if let Some(sel) = web_sys::Event::target(&event).and_then(|t| t.dyn_into::<web_sys::HtmlSelectElement>().ok()) {
                                    text_font.set(sel.value());
                                }
                            }>
                            <option value="Plus Jakarta Sans">"Jakarta"</option>
                            <option value="Inter">"Inter"</option>
                            <option value="Arial">"Arial"</option>
                            <option value="Georgia">"Georgia"</option>
                            <option value="Courier New">"Mono"</option>
                            <option value="Impact">"Impact"</option>
                        </select>
                        <label class="editor-label" for="editorTextSize">{move || format!("{}px", text_size.get())}</label>
                        <input id="editorTextSize" class="editor-range" type="range" min="12" max="220" step="2"
                            prop:value=move || text_size.get().to_string()
                            on:input=move |event| {
                                if let Some(input) = web_sys::Event::target(&event).and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok()) {
                                    if let Ok(v) = input.value().parse::<u32>() { text_size.set(v.clamp(12, 220)); }
                                }
                            }/>
                        <button class="preset" class:active=move || text_bold.get() type="button" on:click=move |_| text_bold.update(|b| *b = !*b)>"B"</button>
                        <button class="preset" class:active=move || text_italic.get() type="button" on:click=move |_| text_italic.update(|b| *b = !*b)>"I"</button>
                        <button class="preset" class:active=move || text_outline.get() type="button" title="Outline / Explode text" on:click=move |_| text_outline.update(|b| *b = !*b)>"Outline"</button>
                        <label class="editor-label" for="editorTextSpacing">{move || format!("Gap {}", text_spacing.get())}</label>
                        <input id="editorTextSpacing" class="editor-range" type="range" min="0" max="32" step="1"
                            prop:value=move || text_spacing.get().to_string()
                            on:input=move |event| {
                                if let Some(input) = web_sys::Event::target(&event).and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok()) {
                                    if let Ok(v) = input.value().parse::<i32>() { text_spacing.set(v.clamp(0, 32)); }
                                }
                            }/>
                        <label class="editor-label" for="editorTextAngle">{move || format!("{}°", text_angle.get())}</label>
                        <input id="editorTextAngle" class="editor-range" type="range" min="-180" max="180" step="5"
                            prop:value=move || text_angle.get().to_string()
                            on:input=move |event| {
                                if let Some(input) = web_sys::Event::target(&event).and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok()) {
                                    if let Ok(v) = input.value().parse::<i32>() { text_angle.set(v.clamp(-180, 180)); }
                                }
                            }/>
                        <input class="editor-range" type="range" min="1" max="12" step="1" aria-label="Outline width"
                            class:hidden=move || !text_outline.get()
                            prop:value=move || text_stroke.get().to_string()
                            on:input=move |event| {
                                if let Some(input) = web_sys::Event::target(&event).and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok()) {
                                    if let Ok(v) = input.value().parse::<u32>() { text_stroke.set(v.clamp(1, 12)); }
                                }
                            }/>
                    </div>
                    <div class="editor-group" class:hidden=move || matches!(tool.get().as_str(), "crop" | "eyedropper")>
                        <label class="editor-label" for="editorOpacity">{move || format!("Opacity {}%", brush_opacity.get())}</label>
                        <input id="editorOpacity" class="editor-range" type="range" min="10" max="100" step="5"
                            prop:value=move || brush_opacity.get().to_string()
                            on:input=move |event| {
                                if let Some(input) = web_sys::Event::target(&event).and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok()) {
                                    if let Ok(v) = input.value().parse::<u8>() {
                                        brush_opacity.set(v.clamp(10, 100));
                                    }
                                }
                            }/>
                        <input class="editor-color" type="color" aria-label="Brush, bucket, or text color"
                            class:hidden=move || !matches!(tool.get().as_str(), "brush" | "bucket" | "text")
                            prop:value=move || brush_color.get()
                            on:input=move |event| {
                                if let Some(input) = web_sys::Event::target(&event).and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok()) {
                                    brush_color.set(input.value());
                                }
                            }/>
                    </div>
                    <div class="editor-group">
                        <button class="preset" type="button" on:click=trim_transparent>"Trim"</button>
                        <button class="preset" type="button" on:click=rotate_cw>"Rotate 90°"</button>
                        <button class="preset" type="button" on:click=move |_| do_flip(true)>"Flip H"</button>
                        <button class="preset" type="button" on:click=move |_| do_flip_v(false)>"Flip V"</button>
                        <button class="preset" type="button" on:click=invert_pixels>"Invert"</button>
                    </div>
                </div>
                <div class=move || format!("editor-body bg-{}", bg.get())
                    style:background-color=move || if bg.get() == "custom" { editor_bg_color.get() } else { String::new() }>
                    <div class="editor-canvas-wrap">
                        <canvas node_ref=canvas_ref class="editor-canvas"
                            class:cursor-crop=move || tool.get() == "crop"
                            on:pointerdown=on_pointer_down
                            on:pointermove=on_pointer_move
                            on:pointerup=stop_drag
                            on:pointercancel=stop_drag
                            on:pointerleave=move |_| {
                                if !dragging.get_untracked() {
                                    cursor_pos.set(None);
                                    hover_rgba.set(None);
                                }
                            }/>
                        <div class="crop-overlay" class:hidden=move || crop_rect.get().is_none()
                            style=move || {
                                let (w, h) = dims.get();
                                if let (Some((x0, y0, x1, y1)), true) = (crop_rect.get(), w > 0 && h > 0) {
                                    format!(
                                        "left:{:.2}%;top:{:.2}%;width:{:.2}%;height:{:.2}%",
                                        x0 / w as f64 * 100.0,
                                        y0 / h as f64 * 100.0,
                                        (x1 - x0) / w as f64 * 100.0,
                                        (y1 - y0) / h as f64 * 100.0,
                                    )
                                } else {
                                    String::new()
                                }
                            }></div>
                    </div>
                </div>
                <div class="editor-statusbar">
                    <span>{move || {
                        let (w, h) = dims.get();
                        if w == 0 { "—".to_string() } else { format!("{w} × {h} px") }
                    }}</span>
                    <span>{move || {
                        match cursor_pos.get() {
                            Some((x, y)) => format!("XY: {x}, {y}"),
                            None => "XY: —".to_string(),
                        }
                    }}</span>
                    <span class="editor-pixel-info">{move || {
                        match hover_rgba.get() {
                            Some([r, g, b, a]) => {
                                let hex = format!("#{r:02x}{g:02x}{b:02x}");
                                view! {
                                    <span class="editor-swatch" style=format!("background:rgba({r},{g},{b},{:.2})", a as f32 / 255.0)></span>
                                    <span>{format!("{hex} · α {a}")}</span>
                                }.into_any()
                            }
                            None => view! { <span>"Pixel: —"</span> }.into_any(),
                        }
                    }}</span>
                    <span>{move || format!("Tool: {}", tool.get().replace('_', " "))}</span>
                    <span>{move || format!("Undo {} · Redo {}", undo_count.get(), redo_count.get())}</span>
                </div>
            </div>
        </div>
    }
}
