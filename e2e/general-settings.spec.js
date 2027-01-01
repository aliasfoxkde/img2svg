import { expect, test } from "@playwright/test";
import { readFile } from "node:fs/promises";
import { gzipSync } from "node:zlib";

test("General settings starts collapsed and remains exclusive with other options", async ({ page }) => {
  await page.goto("/");

  const general = page.locator("details.general-settings");
  await expect(general.locator("> summary")).toHaveText("General Settings");
  await expect(general.locator("> summary")).toHaveCSS("font-weight", "500");
  await expect(general).not.toHaveAttribute("open", "");
  for (const id of ["colors", "resolution", "smooth", "cleanup"]) {
    await expect(page.locator(`#${id}`)).toBeHidden();
  }
  await page.locator("details.general-settings > summary").click();
  await expect(general).toHaveAttribute("open", "");
  for (const id of ["colors", "resolution", "smooth", "cleanup"]) {
    await expect(page.locator(`#${id}`)).toBeVisible();
  }

  await page.getByText("Performance", { exact: true }).click();
  await expect(page.locator("details.advanced").filter({ hasText: "Performance" })).toHaveAttribute("open", "");
  await expect(general).not.toHaveAttribute("open", "");
  await expect(page.locator("#colors")).toBeHidden();

  await page.locator("details.general-settings > summary").click();
  await expect(general).toHaveAttribute("open", "");
  await expect(page.locator("#colors")).toBeVisible();
  await expect(page.locator("#tracer option[value=layered_color]")).toHaveText(/Layered Color · experimental/);
  const reset = page.getByRole("button", { name: "Reset defaults" });
  await expect(reset).toBeVisible();
  await expect(reset).toHaveText("");
  await expect(page.locator("details.general-settings .summary-icon")).toBeVisible();
});

test("mobile workspace uses the panel tabs and keeps Edit inside the source preview", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/");

  await expect(page.getByRole("tab", { name: "Source Image" })).toBeVisible();
  await expect(page.getByRole("tab", { name: "Vector Preview" })).toBeVisible();
  await expect(page.locator(".source-card h2")).toBeHidden();
  await expect(page.locator(".preview-card h2")).toBeHidden();
  await expect(page.locator(".source-drop-wrap #sourceEdit")).toBeAttached();
  await expect(page.locator("#editInput")).toBeHidden();
  await expect(page.locator(".source-drop-wrap .drop")).toHaveCSS("min-height", "144px");
  const sourceTrace = page.locator("#sourceTrace");
  await expect(sourceTrace).toBeVisible();
  await expect(sourceTrace).toHaveCSS("width", "34px");
  const edit = page.getByRole("button", { name: "Edit source image" });
  await expect(edit).toBeVisible();
  await expect(edit).toHaveText("");
  await expect(edit).toHaveCSS("width", "34px");
  await expect(edit.locator("svg")).toHaveAttribute("width", "16");
  await expect(page.locator(".source-drop-wrap #drop")).toBeVisible();
  const sourceRandom = page.getByRole("button", { name: "Load random sample" });
  await expect(sourceRandom).toBeVisible();
  await expect(sourceRandom).toHaveCSS("width", "34px");
  await expect(sourceRandom).toContainText("🎲");
  await expect(page.locator("details.general-settings")).not.toHaveAttribute("open");
  await expect(page.locator("details.general-settings > summary")).toHaveText("General Settings");
  await expect(page.locator("details.general-settings > summary .summary-title")).toHaveCSS("font-weight", "500");
  await expect(sourceRandom).toBeEnabled({ timeout: 20_000 });
  const initialSample = await page.locator("#drop strong").innerText();
  await sourceRandom.click();
  await expect(page.locator("#drop strong")).not.toHaveText(initialSample, { timeout: 20_000 });
  await expect(page.locator("details.general-settings > summary .summary-icon")).toHaveCSS("color", "rgb(251, 191, 36)");
  await expect(page.locator(".hero-actions .desktop-action-label").first()).toBeHidden();

  await expect(page.locator("#sourceTrace")).toBeEnabled({ timeout: 20_000 });
  await page.locator("#sourceTrace").click();
  await page.getByRole("tab", { name: "Vector Preview" }).click();
  await expect(page.locator("#downloads")).toBeVisible({ timeout: 45_000 });
  const previewBtn = page.locator("#previewSvg");
  const downloadBtn = page.locator("#downloadSvg");
  const importBtn = page.locator("#importSvg");
  const shareBtn = page.locator("#shareTrigger");
  await expect(previewBtn).toBeVisible();
  await expect(downloadBtn).toBeVisible();
  await expect(importBtn).toBeVisible();
  await expect(previewBtn.locator(".desktop-action-label")).toBeHidden();
  await expect(downloadBtn.locator(".desktop-action-label")).toBeHidden();
  await expect(importBtn.locator(".desktop-action-label")).toBeHidden();
  const previewBox = await previewBtn.boundingBox();
  const shareBox = await shareBtn.boundingBox();
  expect(previewBox).not.toBeNull();
  expect(shareBox).not.toBeNull();
  expect(Math.abs(previewBox.y - shareBox.y)).toBeLessThan(6);

  const resizeV = page.locator("#previewResizeVertical");
  const resizeH = page.locator("#previewResizeHorizontal");
  await expect(resizeV).toBeVisible();
  await expect(resizeH).toBeVisible();
  await resizeV.click();
  await expect(page.locator("#result")).toHaveClass(/\blayout-vertical\b/);
  await resizeH.click();
  await expect(page.locator("#result")).toHaveClass(/\blayout-horizontal\b/);
  await page.getByRole("button", { name: "Fit", exact: true }).click();
  await expect(page.locator("#result")).not.toHaveClass(/\blayout-horizontal\b/);
  await expect(page.locator("#result")).not.toHaveClass(/\blayout-vertical\b/);
});

test("Color layers render as a grid of color squares and merge via drag and drop", async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.goto("/");
  await page.locator("#file").setInputFiles("crates/web/samples/gradients/rainbow-gradient.jpg");
  await expect(page.locator("#trace")).toBeEnabled({ timeout: 20_000 });
  await page.locator("#trace").click();
  await expect(page.locator("#downloads")).toBeVisible({ timeout: 45_000 });

  await page.locator("details.color-layers-section > summary").click();
  const tiles = page.locator(".layer-grid .layer-tile");
  await expect(tiles.first()).toBeVisible();
  const initialCount = await tiles.count();
  expect(initialCount).toBeGreaterThanOrEqual(2);

  const firstHex = await tiles.nth(0).getAttribute("data-layer-color");
  await tiles.nth(0).dragTo(tiles.nth(1), { steps: 6 });
  await expect(tiles).toHaveCount(initialCount - 1);
  await expect(page.getByRole("status")).toContainText(`Merged ${firstHex} into`);
  const mergedDownloadPromise = page.waitForEvent("download");
  await page.locator("#downloadSvg").click();
  const mergedDownload = await mergedDownloadPromise;
  const mergedSvg = await readFile(await mergedDownload.path(), "utf8");
  expect(mergedSvg.toLowerCase()).not.toContain(firstHex.toLowerCase());
});

test("Vector Preview imports SVG and SVGZ files via picker and drag-and-drop", async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.goto("/");

  const sampleSvg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 40"><path d="M0 0h20v40H0Z" fill="#ff3366"/><path d="M20 0h20v40H20Z" fill="#3366ff"/></svg>`;
  const svgzBuffer = gzipSync(Buffer.from(sampleSvg, "utf8"));

  await page.locator("#importSvgFile").setInputFiles({
    name: "custom-vector.svgz",
    mimeType: "application/gzip",
    buffer: svgzBuffer,
  });
  await expect(page.locator("#downloads")).toBeVisible({ timeout: 10_000 });
  await expect(page.locator("#importSvg")).toBeVisible();
  await expect(page.locator("details.color-layers-section > summary")).toContainText("Color layers (2)");
  await expect(page.getByRole("status")).toContainText("Imported custom-vector.svgz");

  const updatedSvg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 40"><path d="M0 0h10v40H0Z" fill="#11aa44"/><path d="M10 0h10v40H10Z" fill="#eeaa00"/><path d="M20 0h20v40H20Z" fill="#2244cc"/></svg>`;
  const dataTransfer = await page.evaluateHandle((svgContent) => {
    const dt = new DataTransfer();
    dt.items.add(new File([svgContent], "dropped-art.svg", { type: "image/svg+xml" }));
    return dt;
  }, updatedSvg);
  await page.locator("#result").dispatchEvent("drop", { dataTransfer });
  await expect(page.locator("details.color-layers-section > summary")).toContainText("Color layers (3)");
  await expect(page.getByRole("status")).toContainText("Imported dropped-art.svg");

  // Deleting a color must remove it from the exported SVG so re-importing preserves the reduced color count.
  await page.locator("details.color-layers-section > summary").click();
  await page.locator(".layer-grid .layer-tile .layer-remove-btn").first().click();
  await expect(page.locator("details.color-layers-section > summary")).toContainText("Color layers (2)");
  await page.locator("#undoColorEdit").click();
  await expect(page.locator("details.color-layers-section > summary")).toContainText("Color layers (3)");
  await page.locator(".layer-grid .layer-tile .layer-remove-btn").first().click();
  await expect(page.locator("details.color-layers-section > summary")).toContainText("Color layers (2)");
  await page.keyboard.press("Control+z");
  await expect(page.locator("details.color-layers-section > summary")).toContainText("Color layers (3)");
  await page.locator(".layer-grid .layer-tile .layer-remove-btn").first().click();
  await expect(page.locator("details.color-layers-section > summary")).toContainText("Color layers (2)");
  await page.getByRole("button", { name: "Reset color edits" }).click();
  await expect(page.locator("details.color-layers-section > summary")).toContainText("Color layers (3)");
  await page.locator(".layer-grid .layer-tile .layer-remove-btn").first().click();
  await expect(page.locator("details.color-layers-section > summary")).toContainText("Color layers (2)");
  const dlPromise = page.waitForEvent("download");
  await page.locator("#downloadSvg").click();
  const dl = await dlPromise;
  const exportedSvg = await readFile(await dl.path(), "utf8");
  expect(exportedSvg).not.toContain("#11aa44");
  await page.locator("#importSvgFile").setInputFiles({
    name: "reimported.svg",
    mimeType: "image/svg+xml",
    buffer: Buffer.from(exportedSvg, "utf8"),
  });
  await expect(page.locator("details.color-layers-section > summary")).toContainText("Color layers (2)");
});

test("desktop header keeps its labels and each panel has an independent accordion", async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.goto("/");

  await expect(page.locator(".hero-actions .desktop-action-label").first()).toBeVisible();
  await expect(page.locator(".hero-actions .version-picker .desktop-action-label")).toHaveText("Version");
  await expect(page.locator(".hero-actions .history-toggle .desktop-action-label")).toHaveText("History");
  const desktopEdit = page.locator(".source-card > .card-head #editInput");
  await expect(desktopEdit).toBeVisible();
  await expect(desktopEdit).toHaveText("Edit");
  await expect(page.locator("#sourceTrace")).toBeHidden();
  await expect(page.locator("#sourceEdit")).toBeHidden();
  await expect(page.locator("#sourceRandom")).toBeHidden();

  const sourcePerformance = page.locator("#sourcePanel details.advanced").filter({ hasText: "Performance" });
  const previewPolish = page.locator("#vectorPanel details.line-polish");
  await sourcePerformance.locator("summary").click();
  await previewPolish.locator("summary").click();
  await expect(sourcePerformance).toHaveAttribute("open", "");
  await expect(previewPolish).toHaveAttribute("open", "");
});

test("Layered Color traces a gradient as an SVG gradient fill", async ({ page }) => {
  test.setTimeout(120_000);
  await page.goto("/");
  await page.locator("#file").setInputFiles("crates/web/samples/gradients/rainbow-gradient.jpg");
  await page.getByText("Color controls", { exact: true }).click();
  await page.locator("#tracer").selectOption("layered_color");
  await page.locator("#trace").click();
  await expect(page.locator("#downloads")).toBeVisible({ timeout: 120_000 });
  const downloadPromise = page.waitForEvent("download");
  await page.locator("#downloads").getByRole("button", { name: "Download", exact: true }).click();
  const download = await downloadPromise;
  const svg = await readFile(await download.path(), "utf8");
  expect(svg).toContain("<linearGradient ");
  expect(svg).toContain('fill="url(#layered-gradient-');
});

test("Color layers slider reduces gradient colors, Auto Simplify & merging shrink SVG size, and signed sliders accept negatives", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator("#downloads")).toBeVisible({ timeout: 30_000 });

  // Open sample gallery and load Silky gradient 2 (mesh gradient with non-zero sample gradient_stops).
  await page.locator(".sample-picker summary").click();
  await page.locator(".sample-card", { hasText: "Silky gradient 2" }).click();
  await expect(page.locator("#status")).toContainText(/complete|Detected/i, { timeout: 30_000 });
  await page.locator("#trace").click();
  await expect(page.locator("#status")).toContainText(/complete/i, { timeout: 30_000 });

  // Open Color layers panel and verify Auto Simplify reduces colors and shrinks SVG size.
  await page.locator(".layers-panel > summary").click();
  const layerItems = page.locator(".layer-tile");
  await expect(layerItems.first()).toBeVisible({ timeout: 15_000 });
  const initialCount = await layerItems.count();
  expect(initialCount).toBeGreaterThan(10);

  const dlInitialPromise = page.waitForEvent("download");
  await page.locator("#downloadSvg").click();
  const svgInitial = await readFile(await (await dlInitialPromise).path(), "utf8");

  await page.locator("#autoSimplifyColors").click();
  await expect.poll(() => layerItems.count(), { timeout: 10_000 }).toBeLessThan(initialCount);
  const dlSimplifiedPromise = page.waitForEvent("download");
  await page.locator("#downloadSvg").click();
  const svgSimplified = await readFile(await (await dlSimplifiedPromise).path(), "utf8");
  expect(svgSimplified.length).toBeLessThan(svgInitial.length);

  // Lower Color layers slider to 4 — must override sample's gradient_stops and drop color count to <= 4.
  await page.locator(".general-settings > summary").click();
  await page.locator("#colors").evaluate((el) => {
    el.value = "4";
    el.dispatchEvent(new Event("input", { bubbles: true }));
  });
  await expect(page.locator("#colorsValue")).toHaveText("4");
  await page.locator("#trace").click();
  await expect(page.locator("#status")).toContainText(/complete/i, { timeout: 30_000 });
  await expect.poll(() => layerItems.count(), { timeout: 15_000 }).toBeLessThanOrEqual(4);

  // Export before merging, then drag-merge all layers down to 1 color and verify SVG size & elements shrink.
  const dlBeforePromise = page.waitForEvent("download");
  await page.locator("#downloadSvg").click();
  const svgBefore = await readFile(await (await dlBeforePromise).path(), "utf8");

  let remaining = await layerItems.count();
  while (remaining > 1) {
    const src = layerItems.nth(0).locator(".layer-swatch");
    const dst = layerItems.nth(1).locator(".layer-swatch");
    const sb = await src.boundingBox();
    const db = await dst.boundingBox();
    await page.mouse.move(sb.x + sb.width / 2, sb.y + sb.height / 2);
    await page.mouse.down();
    await page.mouse.move(db.x + db.width / 2, db.y + db.height / 2, { steps: 6 });
    await page.mouse.up();
    await expect.poll(() => layerItems.count(), { timeout: 5_000 }).toBe(remaining - 1);
    remaining -= 1;
  }

  const dlAfterPromise = page.waitForEvent("download");
  await page.locator("#downloadSvg").click();
  const svgAfter = await readFile(await (await dlAfterPromise).path(), "utf8");
  expect(svgAfter.length).toBeLessThan(svgBefore.length);
  expect(svgAfter).not.toContain("<linearGradient");
  expect(svgAfter).not.toContain("<mask");

  // Signed range sliders accept negative values.
  await page.getByText("Pre-processing", { exact: true }).click();
  await page.locator("#preContrast").evaluate((el) => {
    el.value = "-40";
    el.dispatchEvent(new Event("input", { bubbles: true }));
  });
  await expect(page.locator("#preContrastValue")).toHaveText("-40");

  await page.getByText("Line polish", { exact: true }).click();
  await page.locator("#lineThickness").evaluate((el) => {
    el.value = "-2";
    el.dispatchEvent(new Event("input", { bubbles: true }));
  });
  await expect(page.locator("#lineThicknessValue")).toHaveText("-2");
});
