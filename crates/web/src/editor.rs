use std::cell::RefCell;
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

fn push_undo(undo: &Rc<RefCell<Vec<web_sys::ImageData>>>, canvas: &web_sys::HtmlCanvasElement) {
    if let Some(data) = snapshot(canvas) {
        let mut stack = undo.borrow_mut();
        if stack.len() >= 12 {
            stack.remove(0);
        }
        stack.push(data);
    }
}

fn draw_image_from_url(
    url: &str,
    canvas: web_sys::HtmlCanvasElement,
    dims: RwSignal<(u32, u32)>,
    undo: Rc<RefCell<Vec<web_sys::ImageData>>>,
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
            ctx.clear_rect(0.0, 0.0, cw as f64, ch as f64);
            let _ = ctx.draw_image_with_html_image_element_and_dw_and_dh(
                &img_clone, 0.0, 0.0, cw as f64, ch as f64,
            );
        }
        undo.borrow_mut().clear();
        dims.set((cw, ch));
    });
    img.set_onload(Some(onload.unchecked_ref()));
    img.set_src(url);
}

#[component]
pub fn InputEditorModal(
    open: RwSignal<bool>,
    source_url: RwSignal<Option<String>>,
    on_apply: Callback<(web_sys::Blob, String)>,
) -> impl IntoView {
    let canvas_ref = NodeRef::<html::Canvas>::new();
    let tool = RwSignal::new("eraser".to_string());
    let brush_size = RwSignal::new(24u32);
    let brush_color = RwSignal::new("#ffffff".to_string());
    let dims = RwSignal::new((0u32, 0u32));
    let crop_rect: RwSignal<Option<(f64, f64, f64, f64)>> = RwSignal::new(None);
    let dragging = RwSignal::new(false);
    let drag_start = RwSignal::new((0.0f64, 0.0f64));
    let undo: Rc<RefCell<Vec<web_sys::ImageData>>> = Rc::new(RefCell::new(Vec::new()));
    let undo_count = RwSignal::new(0usize);

    let undo_for_effect = undo.clone();
    Effect::new(move |_| {
        if open.get() {
            crop_rect.set(None);
            undo_count.set(0);
            if let (Some(url), Some(canvas)) = (source_url.get_untracked(), canvas_ref.get()) {
                draw_image_from_url(&url, canvas, dims, undo_for_effect.clone());
            }
        }
    });

    let undo_for_down = undo.clone();
    let on_pointer_down = move |event: web_sys::PointerEvent| {
        let Some(canvas) = canvas_ref.get() else {
            return;
        };
        event.prevent_default();
        let (x, y) = pointer_to_canvas(&event, &canvas);
        dragging.set(true);
        drag_start.set((x, y));

        let active = tool.get_untracked();
        if active == "crop" {
            crop_rect.set(Some((x, y, x, y)));
            return;
        }
        push_undo(&undo_for_down, &canvas);
        undo_count.set(undo_for_down.borrow().len());
        if let Some(ctx) = canvas_ctx(&canvas) {
            let op = if active == "eraser" {
                "destination-out"
            } else {
                "source-over"
            };
            let _ = ctx.set_global_composite_operation(op);
            ctx.set_line_cap("round");
            ctx.set_line_join("round");
            ctx.set_line_width(brush_size.get_untracked() as f64);
            ctx.set_stroke_style_str(&brush_color.get_untracked());
            ctx.begin_path();
            ctx.move_to(x, y);
            ctx.line_to(x + 0.01, y + 0.01);
            ctx.stroke();
        }
    };

    let on_pointer_move = move |event: web_sys::PointerEvent| {
        if !dragging.get_untracked() {
            return;
        }
        let Some(canvas) = canvas_ref.get() else {
            return;
        };
        let (x, y) = pointer_to_canvas(&event, &canvas);
        if tool.get_untracked() == "crop" {
            let (sx, sy) = drag_start.get_untracked();
            crop_rect.set(Some((sx.min(x), sy.min(y), sx.max(x), sy.max(y))));
            return;
        }
        if let Some(ctx) = canvas_ctx(&canvas) {
            ctx.line_to(x, y);
            ctx.stroke();
        }
    };

    let stop_drag = move |_| {
        if dragging.get_untracked() {
            dragging.set(false);
            if let Some(canvas) = canvas_ref.get() {
                if let Some(ctx) = canvas_ctx(&canvas) {
                    let _ = ctx.set_global_composite_operation("source-over");
                }
            }
        }
    };

    let undo_for_btn = undo.clone();
    let do_undo = move |_| {
        let Some(canvas) = canvas_ref.get() else {
            return;
        };
        let prev = undo_for_btn.borrow_mut().pop();
        undo_count.set(undo_for_btn.borrow().len());
        if let Some(data) = prev {
            canvas.set_width(data.width());
            canvas.set_height(data.height());
            if let Some(ctx) = canvas_ctx(&canvas) {
                let _ = ctx.put_image_data(&data, 0.0, 0.0);
            }
            dims.set((data.width(), data.height()));
            crop_rect.set(None);
        }
    };

    let undo_for_crop = undo.clone();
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
        push_undo(&undo_for_crop, &canvas);
        undo_count.set(undo_for_crop.borrow().len());
        canvas.set_width(cw);
        canvas.set_height(ch);
        if let Some(next_ctx) = canvas_ctx(&canvas) {
            let _ = next_ctx.put_image_data(&region, 0.0, 0.0);
        }
        dims.set((cw, ch));
        crop_rect.set(None);
    };

    let undo_for_rot = undo.clone();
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
        push_undo(&undo_for_rot, &canvas);
        undo_count.set(undo_for_rot.borrow().len());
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
        push_undo(&undo_for_flip, &canvas);
        undo_count.set(undo_for_flip.borrow().len());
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
        push_undo(&undo_for_inv, &canvas);
        undo_count.set(undo_for_inv.borrow().len());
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
    let reset_image = move |_| {
        crop_rect.set(None);
        undo_count.set(0);
        if let (Some(url), Some(canvas)) = (source_url.get_untracked(), canvas_ref.get()) {
            draw_image_from_url(&url, canvas, dims, undo_for_reset.clone());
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

    view! {
        <div class="preview-modal-backdrop editor-backdrop" class:open=move || open.get()
            on:click=move |_| open.set(false)>
            <div class="preview-modal editor-modal" role="dialog" aria-modal="true" aria-label="Edit input image"
                on:click=move |event: web_sys::MouseEvent| event.stop_propagation()>
                <div class="preview-modal-head">
                    <div class="preview-modal-title">
                        <strong>"Edit Input Image"</strong>
                        <span class="preview-modal-meta">{move || {
                            let (w, h) = dims.get();
                            if w == 0 { String::new() } else { format!("{w} × {h} px") }
                        }}</span>
                    </div>
                    <div class="preview-modal-actions">
                        <button class="preset" type="button" disabled=move || undo_count.get() == 0 on:click=do_undo>"Undo"</button>
                        <button class="preset" type="button" on:click=reset_image>"Reset"</button>
                        <button class="btn primary" type="button" on:click=apply_edit>"Apply to Source"</button>
                        <button class="history-close" type="button" aria-label="Close editor" on:click=move |_| open.set(false)>"×"</button>
                    </div>
                </div>
                <div class="editor-toolbar">
                    <div class="editor-group">
                        <button class="preset" class:active=move || tool.get() == "eraser" type="button"
                            on:click=move |_| { tool.set("eraser".to_string()); crop_rect.set(None); }>"Eraser / Mask"</button>
                        <button class="preset" class:active=move || tool.get() == "brush" type="button"
                            on:click=move |_| { tool.set("brush".to_string()); crop_rect.set(None); }>"Brush"</button>
                        <button class="preset" class:active=move || tool.get() == "crop" type="button"
                            on:click=move |_| tool.set("crop".to_string())>"Crop"</button>
                        <button class="preset active" type="button"
                            class:hidden=move || crop_rect.get().is_none()
                            on:click=apply_crop>"Apply Crop"</button>
                    </div>
                    <div class="editor-group" class:hidden=move || tool.get() == "crop">
                        <label class="editor-label" for="editorBrushSize">{move || format!("Size {}px", brush_size.get())}</label>
                        <input id="editorBrushSize" type="range" min="4" max="120" step="2"
                            prop:value=move || brush_size.get().to_string()
                            on:input=move |event| {
                                if let Some(input) = web_sys::Event::target(&event).and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok()) {
                                    if let Ok(v) = input.value().parse::<u32>() {
                                        brush_size.set(v.clamp(4, 120));
                                    }
                                }
                            }/>
                        <input class="editor-color" type="color" aria-label="Brush color"
                            class:hidden=move || tool.get() != "brush"
                            prop:value=move || brush_color.get()
                            on:input=move |event| {
                                if let Some(input) = web_sys::Event::target(&event).and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok()) {
                                    brush_color.set(input.value());
                                }
                            }/>
                    </div>
                    <div class="editor-group">
                        <button class="preset" type="button" on:click=rotate_cw>"Rotate 90°"</button>
                        <button class="preset" type="button" on:click=move |_| do_flip(true)>"Flip H"</button>
                        <button class="preset" type="button" on:click=move |_| do_flip_v(false)>"Flip V"</button>
                        <button class="preset" type="button" on:click=invert_pixels>"Invert"</button>
                    </div>
                </div>
                <div class="editor-body bg-checker">
                    <div class="editor-canvas-wrap">
                        <canvas node_ref=canvas_ref class="editor-canvas"
                            class:cursor-crop=move || tool.get() == "crop"
                            on:pointerdown=on_pointer_down
                            on:pointermove=on_pointer_move
                            on:pointerup=stop_drag
                            on:pointerleave=stop_drag/>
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
            </div>
        </div>
    }
}
