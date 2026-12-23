use qrcodegen::{QrCode, QrCodeEcc};
use std::fmt;
use wasm_bindgen::JsCast;

pub const MAX_SHARE_LINK_BYTES: usize = 500_000;
pub const MAX_FIRECRAFT_BRIDGE_BYTES: usize = 16 * 1024 * 1024;
const FIRECRAFT_BASE_URL: &str = "https://aliasfoxkde.github.io/FireCraft/app/";

pub fn firecraft_bridge_limit_error(svg_bytes: usize) -> Option<String> {
    (svg_bytes > MAX_FIRECRAFT_BRIDGE_BYTES).then(|| {
        format!(
            "SVG is {} MiB, above FireCraft's 16 MiB import limit. Download SVG to continue.",
            svg_bytes / (1024 * 1024)
        )
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FireCraftUrlError {
    DirectLinkTooLarge {
        size_bytes: usize,
        limit_bytes: usize,
    },
}

impl fmt::Display for FireCraftUrlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DirectLinkTooLarge {
                size_bytes,
                limit_bytes,
            } => write!(
                f,
                "SVG is {} KB (over the {} KB direct-link limit). Use Open in FireCraft or Download SVG.",
                size_bytes / 1024,
                limit_bytes / 1024
            ),
        }
    }
}

pub fn output_svg_name(raw: &str) -> String {
    let candidate = raw.split('·').next().unwrap_or(raw).trim();
    let basename = candidate.rsplit(['/', '\\']).next().unwrap_or(candidate);
    let safe: String = basename
        .chars()
        .filter(|ch| !ch.is_control())
        .take(160)
        .collect();
    let safe = safe.trim().trim_end_matches(".svg").trim();
    if safe.is_empty() {
        "img2svg-output.svg".to_string()
    } else {
        format!("{safe}.svg")
    }
}

pub fn base64url_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as usize;
        let b1 = chunk.get(1).copied().unwrap_or(0) as usize;
        let b2 = chunk.get(2).copied().unwrap_or(0) as usize;
        out.push(TABLE[b0 >> 2] as char);
        out.push(TABLE[((b0 & 0x03) << 4) | (b1 >> 4)] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((b1 & 0x0f) << 2) | (b2 >> 6)] as char);
        }
        if chunk.len() > 2 {
            out.push(TABLE[b2 & 0x3f] as char);
        }
    }
    out
}

pub fn percent_encode_component(input: &str) -> String {
    let mut output = String::with_capacity(input.len());
    for byte in input.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte) {
            output.push(byte as char);
        } else {
            output.push_str(&format!("%{byte:02X}"));
        }
    }
    output
}

pub fn firecraft_direct_url(svg: &str, name: &str) -> Result<(String, usize), FireCraftUrlError> {
    // Preserve the exact final edited artwork. Even metadata attributes and
    // whitespace may be meaningful to downstream consumers, so link creation
    // never rewrites or optimizes the SVG to fit a transport limit.
    let bytes = svg.len();
    if bytes > MAX_SHARE_LINK_BYTES {
        return Err(FireCraftUrlError::DirectLinkTooLarge {
            size_bytes: bytes,
            limit_bytes: MAX_SHARE_LINK_BYTES,
        });
    }
    let url = format!(
        "{FIRECRAFT_BASE_URL}#import-svg-b64={}&import-name={}",
        base64url_encode(svg.as_bytes()),
        percent_encode_component(name)
    );
    Ok((url, bytes))
}

pub fn svg_data_uri(svg: &str) -> String {
    let encoded = base64url_encode(svg.as_bytes())
        .replace('-', "+")
        .replace('_', "/");
    let padded = format!("{encoded}{}", "=".repeat((4 - encoded.len() % 4) % 4));
    format!("data:image/svg+xml;base64,{padded}")
}

pub fn copy_svg_css(svg: &str) -> String {
    format!(
        "img.img2svg-artwork {{ content: url(\"{}\"); display: block; max-width: 100%; height: auto; }}",
        svg_data_uri(svg)
    )
}

pub fn copy_svg_html(svg: &str, name: &str) -> String {
    let alt: String = name.chars().take(160).collect();
    let alt = alt
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;");
    format!(
        "<!doctype html><html lang=\"en\"><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{alt}</title><body><img src=\"{}\" alt=\"{alt}\" style=\"display:block;max-width:100%;height:auto\"></body></html>",
        svg_data_uri(svg)
    )
}

pub fn qr_svg_for_url(url: &str) -> Result<String, String> {
    let qr = QrCode::encode_text(url, QrCodeEcc::Medium)
        .map_err(|_| "This artwork's FireCraft link is too large for one QR code.".to_string())?;
    let size = qr.size();
    let extent = size + 8;
    let mut paths = String::new();
    for y in 0..size {
        for x in 0..size {
            if qr.get_module(x, y) {
                paths.push_str(&format!("M{} {}h1v1h-1z", x + 4, y + 4));
            }
        }
    }
    Ok(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {extent} {extent}\" shape-rendering=\"crispEdges\"><path fill=\"#fff\" d=\"M0 0h{extent}v{extent}H0z\"/><path fill=\"#000\" d=\"{paths}\"/></svg>"
    ))
}

pub fn qr_png_data_url(url: &str) -> Result<String, String> {
    let qr = QrCode::encode_text(url, QrCodeEcc::Medium)
        .map_err(|_| "This artwork's FireCraft link is too large for one QR code.".to_string())?;
    let scale = 8;
    let extent = (qr.size() + 8) * scale;
    let canvas = web_sys::window()
        .and_then(|window| window.document())
        .ok_or("Could not create QR image canvas.")?
        .create_element("canvas")
        .map_err(|_| "Could not create QR image canvas.")?
        .dyn_into::<web_sys::HtmlCanvasElement>()
        .map_err(|_| "Could not create QR image canvas.")?;
    canvas.set_width(extent as u32);
    canvas.set_height(extent as u32);
    let ctx = canvas
        .get_context("2d")
        .map_err(|_| "Could not render QR image.")?
        .ok_or("Could not render QR image.")?
        .dyn_into::<web_sys::CanvasRenderingContext2d>()
        .map_err(|_| "Could not render QR image.")?;
    ctx.set_fill_style_str("#ffffff");
    ctx.fill_rect(0.0, 0.0, extent as f64, extent as f64);
    ctx.set_fill_style_str("#000000");
    for y in 0..qr.size() {
        for x in 0..qr.size() {
            if qr.get_module(x, y) {
                ctx.fill_rect(
                    ((x + 4) * scale) as f64,
                    ((y + 4) * scale) as f64,
                    scale as f64,
                    scale as f64,
                );
            }
        }
    }
    canvas
        .to_data_url_with_type("image/png")
        .map_err(|_| "Could not encode QR PNG.".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_names_are_basename_only_and_have_one_svg_extension() {
        assert_eq!(output_svg_name("../art/猫.svg · original"), "猫.svg");
        assert_eq!(output_svg_name("  \u{0007}  "), "img2svg-output.svg");
        assert_eq!(output_svg_name("icon"), "icon.svg");
    }

    #[test]
    fn link_builder_is_stable_lossless_and_percent_encodes_unicode_filename() {
        let source = "<svg data-owner=\"user\"><path d=\"M0 0L1 1\"/></svg>";
        let (url, bytes) = firecraft_direct_url(source, "猫 & icon.svg").unwrap();
        assert!(url.starts_with(FIRECRAFT_BASE_URL));
        assert!(url.contains("import-name=%E7%8C%AB%20%26%20icon.svg"));
        assert_eq!(bytes, source.len());
        assert_eq!(
            url,
            firecraft_direct_url(source, "猫 & icon.svg").unwrap().0
        );
        let unicode_payload = "<svg>猫</svg>";
        assert_eq!(
            firecraft_direct_url(unicode_payload, "icon.svg").unwrap().1,
            unicode_payload.len()
        );
    }

    #[test]
    fn direct_link_limit_uses_exact_utf8_bytes_and_has_a_typed_error() {
        let wrapper = "<svg></svg>";
        let below_body = "x".repeat(MAX_SHARE_LINK_BYTES - wrapper.len() - 1);
        let below_limit = format!("<svg>{below_body}</svg>");
        assert_eq!(below_limit.len(), MAX_SHARE_LINK_BYTES - 1);
        assert!(firecraft_direct_url(&below_limit, "icon.svg").is_ok());

        let max_body = "x".repeat(MAX_SHARE_LINK_BYTES - wrapper.len());
        let at_limit = format!("<svg>{max_body}</svg>");
        assert_eq!(at_limit.len(), MAX_SHARE_LINK_BYTES);
        assert!(firecraft_direct_url(&at_limit, "icon.svg").is_ok());

        let over_limit = format!("{at_limit}x");
        assert_eq!(
            firecraft_direct_url(&over_limit, "icon.svg"),
            Err(FireCraftUrlError::DirectLinkTooLarge {
                size_bytes: MAX_SHARE_LINK_BYTES + 1,
                limit_bytes: MAX_SHARE_LINK_BYTES,
            })
        );
        assert_eq!(
            FireCraftUrlError::DirectLinkTooLarge {
                size_bytes: MAX_SHARE_LINK_BYTES + 1,
                limit_bytes: MAX_SHARE_LINK_BYTES,
            }
            .to_string(),
            "SVG is 488 KB (over the 488 KB direct-link limit). Use Open in FireCraft or Download SVG."
        );
    }

    #[test]
    fn firecraft_bridge_limit_is_distinct_and_inclusive_at_16_mib() {
        assert!(firecraft_bridge_limit_error(MAX_FIRECRAFT_BRIDGE_BYTES - 1).is_none());
        assert!(firecraft_bridge_limit_error(MAX_FIRECRAFT_BRIDGE_BYTES).is_none());
        assert_eq!(
            firecraft_bridge_limit_error(MAX_FIRECRAFT_BRIDGE_BYTES + 1).as_deref(),
            Some("SVG is 16 MiB, above FireCraft's 16 MiB import limit. Download SVG to continue.")
        );
    }

    #[test]
    fn copy_css_and_html_embed_the_full_svg_as_base64() {
        let svg = "<svg xmlns=\"http://www.w3.org/2000/svg\"><path d=\"M0 0L1 1\"/></svg>";
        let css = copy_svg_css(svg);
        let html = copy_svg_html(svg, "<icon&\".svg");
        let uri = svg_data_uri(svg);
        assert!(css.contains(&uri));
        assert!(html.contains(&uri));
        assert!(html.contains("&lt;icon&amp;&quot;.svg"));
        assert!(!html.contains("<svg"));
    }

    #[test]
    fn qr_svg_contains_quiet_zone_and_is_deterministic() {
        let url = "https://example.test/FireCraft/#import-svg-b64=abc";
        let a = qr_svg_for_url(url).unwrap();
        assert_eq!(a, qr_svg_for_url(url).unwrap());
        assert!(a.contains("shape-rendering=\"crispEdges\""));
        assert!(a.contains("viewBox=\"0 0 "));
        assert!(a.contains("M4 4h1v1h-1z"));
    }

    #[test]
    fn qr_capacity_errors_are_clear() {
        let too_large = "x".repeat(8_000);
        assert!(qr_svg_for_url(&too_large)
            .unwrap_err()
            .contains("too large for one QR code"));
    }
}
