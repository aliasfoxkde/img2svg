# UI specification — export toolbar, Share menu, QR and compact export grid

## 1. Goals and boundaries

Consolidate output actions, keep common operations discoverable, make sharing work across desktop and mobile, and reduce excess density in the secondary export grid.

The UI work is scoped to the current Rust/Leptos application under `crates/web`. Do not update the legacy `site/` app unless the agent verifies it remains a supported user-facing surface and records the reason parity is required.

All sharing is client-side. Do not upload artwork, introduce a hosted QR generator, add tracking, or create a URL shortener/service as part of this initiative.

## 2. Primary output toolbar

Use this order:

1. **Preview** — opens the existing preview modal. Rename the visible label `Preview SVG` to `Preview`.
2. **Download** — downloads SVG. Rename `Download SVG` to `Download`.
3. Existing SVGZ and ZIP download actions remain available and keep their behavior.
4. **Share** — place the trigger at the end of the primary output action row.

Do not move Share ahead of Preview or Download. Preserve preview, filename behavior, status feedback, current download formats, and file contents.

## 3. Share disclosure contents

Use a compact anchored disclosure/popover. Prefer a disclosure containing ordinary buttons; do not apply `role="menu"` unless the complete menu keyboard/focus model is implemented.

Menu contents, in this order:

**Copy**
- Copy SVG
- Copy CSS
- Copy HTML

**Share**
- QR Code
- Share via Device

**FireCraft**
- Copy FireCraft Link
- Open in FireCraft

Use subtle section labels or dividers. The FireCraft logo may appear beside FireCraft actions, but avoid large badges or multiple decorative icons. Keep labels explicit; do not leave an ambiguous generic `Share` action inside the menu.

### 3.1 One canonical output and one canonical FireCraft URL

All actions must operate on the current final SVG used by Preview/Download, including post-processing and user layer/color edits. Verify the actual state/data flow rather than assuming that a variable named `svg_text` is always the final edited result.

Create one pure, testable payload/URL builder and reuse it for Copy FireCraft Link, QR Code, and Share via Device. It must:
- Accept the exact current final SVG and a sanitized output filename.
- Produce the existing FireCraft `#import-svg-b64=...` URL and `import-name` fragment.
- Measure payload limits in UTF-8 bytes, not Rust string character count.
- Use the existing base64url format and exact FireCraft origin/path.
- Return a typed failure when the SVG exceeds the img2svg direct-link policy; never substitute a generic img2svg home-page URL and pretend it shares the artwork.
- Keep the img2svg 500,000-byte direct-link policy separate from FireCraft's 16 MiB external-import limit and from QR capacity.

**Important existing-code finding:** `compact_svg_for_share_link()` currently calls `minify_svg()`, then `clean_paths(..., 0.0, 1)`, and may call `clean_paths(..., 0.5, 2)`. The latter operations invoke path smoothing/simplification; this is not merely lossless minification and can change geometry. Audit this deliberately. Default sharing must preserve the final output geometry. Prefer lossless `minify_svg()` only. Any lossy share optimization must be a separate, explicit, opt-in operation with a visible quality warning and visual regression tests; do not silently alter artwork to make a link fit.

The 500,000-byte policy is an img2svg-side direct-link cutoff, not a claim that every browser handles a 500 KB URL reliably. Verify current browser behavior and FireCraft protocol compatibility before raising it. Never infer that a payload accepted by FireCraft's message bridge is suitable for a URL or QR code.

### 3.2 Copy SVG

- Copy the exact current final SVG.
- Show success only after `navigator.clipboard.writeText()` resolves.
- Report unavailable clipboard APIs, insecure-context restrictions, and denied writes accurately.
- Do not copy the raw trace if the preview/export path shows edited SVG.

### 3.3 Copy CSS

- Produce valid, useful CSS for the complete current SVG, including normal path-based artwork and gradients.
- Embed the exact SVG bytes as a base64 data URI: `data:image/svg+xml;base64,...`.
- Use a safe reusable class selector (for example `.img2svg-artwork`); do not derive a CSS selector directly from an untrusted filename.
- Include responsive sizing and a usable intrinsic aspect ratio when it can be derived safely from a valid viewBox or width/height pair.
- Quote/escape the data URI correctly. Do not reference external resources or fetch remote content.
- Do not route this menu action through `simple_gradient()`; that function intentionally supports only a narrow single-gradient case.

### 3.4 Copy HTML

- Produce a standalone minimal HTML document or clearly documented HTML fragment containing an `<img>` whose `src` is the base64 SVG data URI.
- Derive a meaningful alt string from a sanitized basename; HTML-escape at least `&`, `<`, `>`, `"` and `'`.
- Include responsive sizing (`max-width: 100%; height: auto`) and no external dependencies.
- Do not inject raw SVG markup into an HTML attribute.
- Test Unicode, quotes, angle brackets, path separators, control characters, empty names, and long names.

The existing downloadable CSS/HTML export tiles are a separate export contract and currently support only simple gradients. Keep that behavior and its tests intact unless broadening downloadable exports is separately designed and validated.

### 3.5 QR Code — exact payload and limits

The QR code must encode the same canonical FireCraft direct-import URL returned by the URL builder. It must **not** encode raw SVG markup, a generic img2svg landing page, or the `postMessage` handoff URL.

Reason: the FireCraft `postMessage` flow depends on an opener window and a live version-1 message handshake. A camera scan in another device/browser has no such opener relationship. A QR code must therefore use the direct hash-import URL.

- Open an accessible QR preview dialog from the Share disclosure.
- Generate locally in the browser; never call a remote QR API.
- Use QR Code Model 2 and an encoder that selects the smallest version able to hold the URL.
- Default to error-correction level **M**. Do not silently lower the error-correction level to force an oversized URL to fit.
- Let the encoder determine whether the complete URL fits. QR capacity depends on version, encoding mode, and error-correction level; do not use a fixed generic character-count cutoff.
- If the URL builder rejects the payload or the QR encoder reports it cannot fit, disable/unavailable-state the QR action and explain that the artwork is too large for a direct QR link. Offer Copy FireCraft Link when it is valid, and Open in FireCraft from the current device as the larger-payload alternative.
- Display the QR with a proper four-module quiet zone, dark modules on a solid light background, high contrast, crisp edges, and no logo overlay or decorative module shapes.
- Provide **Download QR SVG** and **Download QR PNG**. Keep the SVG vector-clean and self-contained. Render PNG at integer pixels per module so edges remain crisp; do not resample a low-resolution bitmap.
- Provide a visible indication that scanning opens the artwork in FireCraft Web, not the img2svg editor.
- Show the encoded destination/filename in an accessible way and provide a copy-link affordance in the dialog only if it reuses the same canonical URL.
- Close the dialog on Escape and explicit close; restore focus to the QR Code trigger. Do not announce a QR as ready until generation succeeds.

Never split a normal FireCraft link across multiple QR symbols or use Structured Append unless a multi-symbol import protocol is deliberately designed on the FireCraft side. A multi-symbol QR is not a compatible substitute for the current single-URL import contract.

### 3.6 Share via Device

Use the browser Web Share API (`navigator.share`) to open the native share sheet with the canonical FireCraft URL, a useful title, and optional text.

- Call it directly from the Share via Device click handler while transient user activation is available. Do not defer the call behind unrelated asynchronous work.
- Feature-detect the API. It is not supported by every widely used browser and requires a secure context in supporting browsers.
- On unsupported browsers, fall back to Copy FireCraft Link and report that the link was copied.
- Handle promise resolution, user cancellation (`AbortError`), and other errors distinctly. Cancellation is not success and should not silently disappear. Do not report a successful share merely because the API exists.
- Do not assume a share target, application, or device. The browser/OS decides which targets are available.
- If the canonical direct URL cannot be built, do not share the generic site URL; report why and direct the user to Open in FireCraft/Download SVG.

### 3.7 Copy FireCraft Link

- Preserve the existing hash import format:
  `https://aliasfoxkde.github.io/FireCraft/app/#import-svg-b64=...&import-name=...`
- Reuse the canonical URL builder and base64url encoder; do not reimplement URL construction in individual buttons.
- Preserve the 500,000-byte img2svg direct-link cutoff unless real cross-browser testing justifies a change.
- Oversized payloads must produce a clear unavailable/error state, not a truncated URL or generic landing-page link.

### 3.8 Open in FireCraft

- Call the existing `open_in_firecraft()` implementation and preserve the direct-hash path for smaller payloads and version-1 `postMessage` handshake for larger payloads.
- Preserve exact target origin, source-window validation, version checks, listener cleanup, timeout handling, and popup-blocked errors.
- Do not change FireCraft protocol names, origin, payload schema, or its 16 MiB import limit as part of the menu change.
- Before opening the message bridge, measure the outgoing SVG in UTF-8 bytes and reject payloads above FireCraft's 16 MiB external-import limit with an actionable Download SVG message. Do not open a window that cannot accept the payload.
- Verify compatibility against FireCraft's current source before changing constants. Its current `app/src/external_import.rs` documents a 16 MiB message/hash import ceiling and the `firecraft:ready` → `firecraft:import` → `firecraft:imported` version-1 handshake.

## 4. Disclosure, dialog and accessibility

- Trigger is a real `type="button"` with accessible name `Share`, `aria-expanded`, and `aria-controls`. Use `aria-haspopup="true"` only if it accurately describes the implemented popup semantics.
- For a simple disclosure, use normal buttons and natural Tab order; do not add menu roles without arrow-key navigation, Home/End, and managed focus.
- Close the disclosure on outside pointer interaction and Escape; restore focus to the trigger on Escape.
- Keep the disclosure in the viewport and outside clipped/overflow-hidden export containers; align to the right edge where possible.
- QR preview behaves as an accessible modal/dialog: labelled title, described destination, close control, Escape handling, focus containment only if it is truly modal, and focus return.
- Disabled actions must expose a programmatic disabled state and a concise reason (not only a tooltip).
- Use the existing live status region for asynchronous clipboard, native share, FireCraft, and QR-generation outcomes.
- Test keyboard-only use, screen readers, touch, 200% zoom, reduced motion, and both color themes.

## 5. Other export formats grid

The current `.export-grid` is four columns and `.export-tile` uses `padding: 10px 8px`. This is the specific source of the overly spacious four-item layout.

Target behavior:
- Wide desktop: 6 columns when the actual export-card width permits.
- Normal desktop / narrower card: 5 columns.
- Tablet: 3 columns.
- Phone: 2 columns.
- No horizontal overflow or text clipping at 200% browser zoom.
- Use a CSS grid responsive to the actual card width (container query where supported, otherwise measured breakpoints or `auto-fit/minmax`); do not hard-code six columns at all widths.
- Reduce tile padding toward 6–8px vertical and 4–6px horizontal, then visually tune. Target a consistent compact height and legible labels around 12px.
- Reduce excess item gap toward 6px and unnecessary vertical padding around the section where it does not impair hierarchy.
- Preserve disabled, hover, focus-visible, touch-target and theme contrast behavior. Do not make mobile hit areas unusably small; density should come from grid/spacing, not tiny controls.
- Keep raster scale control aligned and prevent it colliding with the grid.

## 6. Keep existing export formats intact

Share-menu Copy CSS/HTML and downloadable CSS/HTML tiles are separate behaviors. The current `img2svg_core::export::simple_gradient()` deliberately rejects traced paths, masks, images and multi-gradient SVGs. Do not silently remove or broaden that download contract. Copy CSS/HTML should support full SVG through data-URI embedding and have their own tests.

## 7. Acceptance checklist

- [ ] Labels are exactly `Preview` and `Download`; Share is last in the primary output toolbar.
- [ ] Disclosure groups Copy, Share and FireCraft actions in the specified order.
- [ ] Every action uses the exact current final edited SVG/output.
- [ ] One canonical FireCraft URL builder is reused by Copy Link, QR and native Share.
- [ ] Share URL generation is lossless by default; no hidden path smoothing/simplification.
- [ ] Copy CSS and HTML work for path-based, gradient, transparent, and unusual-filename cases.
- [ ] QR dialog shows the correct FireCraft direct-import URL; QR decode returns the exact URL.
- [ ] QR generation uses error-correction M, a four-module quiet zone, and clear capacity failure; no automatic ECC downgrade.
- [ ] QR SVG/PNG exports scan at normal screen and print sizes on multiple devices.
- [ ] Native share uses a user gesture, detects unsupported browsers, handles cancellation/rejection, and falls back to copying only when appropriate.
- [ ] No generic homepage is shared when a payload is over limit.
- [ ] FireCraft direct hash and postMessage paths remain compatible; large payload bridge still works.
- [ ] Clipboard denial, unavailable APIs, popup blocking, message timeout and malformed/oversized URL states are clear.
- [ ] Disclosure/dialog keyboard behavior, Escape, focus return and screen-reader labels work.
- [ ] Other export formats use 5–6 desktop columns, 3 tablet, 2 phone, with reduced padding.
- [ ] No horizontal overflow; controls remain usable at 200% zoom and in both themes.
- [ ] Existing vector/raster downloads, preview, and status feedback remain functional.
