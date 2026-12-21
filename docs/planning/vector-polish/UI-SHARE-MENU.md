# UI specification — export toolbar, Share menu and compact export grid

## 1. Goals

Consolidate related output actions, reduce clutter, keep common actions immediately visible, and make the secondary export controls denser without making them cramped.

The UI change is scoped to the Rust/Leptos application under `crates/web`. Do not update the legacy `site/` app unless the agent confirms it is still a supported user-facing surface and explicitly records why parity is required.

## 2. Primary toolbar

Use this order:

1. **Preview** — opens the existing preview modal. Replace the visible label `Preview SVG` with `Preview`.
2. **Download** — downloads SVG. Replace `Download SVG` with `Download`.
3. Existing SVGZ and ZIP actions remain available and keep their existing behavior.
4. **Share** — place the Share control at the end of the primary action row, after all download actions. Use the existing share icon, with a small dropdown indicator if it improves discoverability.

Do not move Share ahead of Preview or Download. Do not remove the current preview modal, download naming, status feedback, or file content.

## 3. Share dropdown

Use a compact anchored dropdown/menu rather than a permanently visible Share section. The menu trigger should be a real button and appear last in the primary output toolbar.

Menu contents, in this order:

**Copy**
- Copy SVG
- Copy CSS
- Copy HTML

**FireCraft**
- Copy FireCraft Link
- Open in FireCraft

Use small section labels or a subtle divider to distinguish the two groups. The FireCraft logo may appear beside FireCraft actions, but do not add a large badge or multiple decorative icons.

### Action contracts

**Copy SVG**
- Copy the current final SVG shown in the preview/export path, including post-processing and user layer/color edits.
- Show success only after clipboard writing resolves; show a useful error if permission/API access is denied.
- Do not copy the raw base SVG when the displayed/exported SVG is the edited result.

**Copy CSS**
- Produce a usable CSS snippet for the complete current SVG, not just a gradient-only export.
- Preferred representation: embed the SVG as a base64 data URI in `background-image: url("data:image/svg+xml;base64,...")`.
- Include a reusable class selector and intrinsic width/height or aspect ratio derived safely from the SVG viewBox/dimensions. Keep output valid CSS, avoid unescaped quotes, and do not fetch remote resources.
- Do not use the existing `simple_gradient()`-only CSS download function as the implementation for this menu item; that function deliberately rejects traced path SVGs.
- If the current SVG cannot be safely encoded or dimensions cannot be determined, report the issue rather than copying an incomplete snippet.

**Copy HTML**
- Produce a complete, usable HTML fragment or minimal standalone HTML document that embeds the current SVG through a base64 data URI in an `<img>` element.
- Include a safe, meaningful `alt` string based on the sanitized output filename; escape it for HTML.
- Include responsive sizing (for example, max-width: 100%; height: auto) and no external dependencies.
- Do not inline raw SVG markup into an HTML attribute without correct encoding.

**Copy FireCraft Link**
- Preserve the existing hash-based import format:
  `https://aliasfoxkde.github.io/FireCraft/app/#import-svg-b64=...`
  plus the encoded import name.
- Reuse the existing compaction routine and base64url encoder.
- Respect the existing img2svg-side 500,000-byte direct-link limit. If the compacted SVG exceeds the limit, disable the action or show a clear explanation directing the user to Open in FireCraft; never emit an oversized or truncated URL.
- Do not assume this link path has the same practical browser URL limit as FireCraft's message bridge.

**Open in FireCraft**
- Call the existing `open_in_firecraft()` implementation and preserve its direct-hash path for smaller payloads and version-1 `postMessage` handshake for larger payloads.
- Preserve origin validation, target-window/source validation, listener cleanup, timeout handling and popup-blocked errors.
- Do not change the FireCraft protocol or origin as part of this UI-only consolidation.
- FireCraft's current repository documents the hash import and a version-1 `postMessage` flow; its documented external import limit is 16 MiB. Verify against its live code/docs before changing constants.

### Menu behavior and accessibility

- Trigger: `type="button"`, accessible name `Share`, `aria-haspopup="menu"`, `aria-expanded`, and `aria-controls` referencing the menu.
- Menu opens adjacent to the trigger, aligned to the right edge where space permits. It must remain inside the viewport and not be clipped by the export card/container.
- Menu items are buttons for copy/open actions. Use semantic menu roles only if implementing the full WAI-ARIA menu keyboard model. A simpler disclosure containing normal buttons is acceptable and may be preferable if full roving focus behavior would be brittle.
- Keyboard: Enter/Space toggles; Escape closes and returns focus to the trigger; Tab follows a logical order; do not trap focus in a simple disclosure. If using `role="menu"`, implement arrow-key navigation, Home/End and focus management per the WAI-ARIA APG.
- Close on outside pointer interaction and after a menu action. Do not close before asynchronous clipboard feedback can be announced.
- Disabled states must be both visually apparent and programmatically exposed. Add concise explanatory titles/help text for unavailable FireCraft Link cases.
- Expose status updates through the existing live status region. Do not report success before clipboard or bridge acknowledgement.
- Test narrow viewports, zoom, light/dark themes, touch and keyboard-only use.

The WAI-ARIA menu-button pattern is a reference, not a requirement to use ARIA menu semantics blindly: https://www.w3.org/WAI/ARIA/apg/patterns/menu-button/

## 4. Other export formats grid

The current `.export-grid` is four columns and `.export-tile` uses `padding: 10px 8px`. This is the specific source of the overly spacious 4-item layout.

Target behavior:
- Wide desktop: 6 columns when the available card width permits.
- Normal desktop / narrower card: 5 columns.
- Tablet: 3 columns.
- Phone: 2 columns.
- No horizontal overflow or text clipping at browser zoom 200%.
- Use a CSS grid with responsive breakpoints or `auto-fit/minmax` plus measured min tile width; do not hard-code a six-column layout at all widths.
- Reduce vertical/horizontal tile padding substantially (target about 6–8px vertical and 4–6px horizontal, then visually tune), keep a consistent compact tile height, and maintain legible 12px-ish labels.
- Reduce excess gap between grid items (target 6px) and unnecessary vertical padding around the export section where it does not impair hierarchy.
- Preserve disabled states, hover/focus states, touch targets and theme contrast. Do not make buttons smaller than a usable target on mobile; compact density should come from columns/spacing, not tiny hit areas.
- Keep the grid responsive to the actual export-card width, not only the window width.

Existing relevant rules are in `crates/web/styles.css`: `.export-grid`, `.export-tile`, `.export-section`, and `.downloads`. There are repeated `.share-row` and `.firecraft-btn` overrides later in the stylesheet; consolidate only the rules touched by this work and avoid a general stylesheet rewrite.

## 5. Keep existing export formats intact

The menu actions are copy/share operations. Existing downloadable CSS/HTML export tiles currently support simple linear/radial gradient SVGs only, through `img2svg_core::export::simple_gradient()`. Do not silently remove or broaden that export contract. If broadening downloadable CSS/HTML is desirable, treat it as a separately tested improvement and keep existing gradient fidelity tests.

## 6. Acceptance checklist

- [ ] Visible labels exactly `Preview` and `Download`.
- [ ] Share is last in the primary output toolbar.
- [ ] Share menu has the five requested actions, clearly grouped.
- [ ] Copy SVG copies the final edited SVG.
- [ ] Copy CSS produces valid embeddable CSS for a normal path-based SVG and a gradient SVG.
- [ ] Copy HTML produces valid HTML for normal and gradient SVGs.
- [ ] FireCraft link retains its byte limit and handles oversized files clearly.
- [ ] Open in FireCraft still succeeds for direct-link and postMessage paths.
- [ ] Clipboard denial, unavailable APIs, popup blocking and postMessage timeout surface useful errors.
- [ ] Escape, Tab, Enter/Space, outside-click and focus return work.
- [ ] Other export formats show 5 or 6 items per row on desktop, 3 on tablet and 2 on phone, with reduced excess padding.
- [ ] No horizontal overflow; controls remain legible at 200% zoom and in both themes.
- [ ] Existing raster/vector downloads, preview and status messages still work.
