import AxeBuilder from "@axe-core/playwright";
import { expect, test } from "@playwright/test";
import { createHash } from "node:crypto";
import jsQR from "jsqr";
import { readFile } from "node:fs/promises";
import { PNG } from "pngjs";

const sample = "crates/web/samples/flat-color/spring-bird.svg";

test("edited SVG share actions, QR download and narrow layout work locally", async ({
  page,
  context,
}, testInfo) => {
  test.setTimeout(180_000);
  const externalRequests = [];
  const localOrigin = new URL(testInfo.project.use.baseURL).origin;
  page.on("request", (request) => {
    if (new URL(request.url()).origin !== localOrigin) {
      externalRequests.push(request.url());
    }
  });
  await context.grantPermissions(["clipboard-read", "clipboard-write"]);
  await page.addInitScript(() => {
    localStorage.setItem("img2svg-config", JSON.stringify({
      version: 3,
      settings: { simplify: 1, min_area: 0 },
    }));
  });
  await page.goto("/");
  await page.waitForFunction(() => Boolean(navigator.serviceWorker?.controller));

  await page.evaluate(async () => {
    const canvas = document.createElement("canvas");
    canvas.width = 4;
    canvas.height = 4;
    const context = canvas.getContext("2d");
    context.fillStyle = "#2784d0";
    context.fillRect(0, 0, 4, 4);
    const blob = await new Promise((resolve) => canvas.toBlob(resolve, "image/png"));
    await navigator.clipboard.write([new ClipboardItem({ "image/png": blob })]);
  });
  await page.locator("#drop").click({ button: "right" });
  const sourceMenu = page.getByRole("menu", { name: "Source image actions" });
  await expect(sourceMenu).toBeVisible();
  const sourceAccessibility = await new AxeBuilder({ page })
    .withTags(["wcag2a", "wcag2aa", "wcag2aaa", "wcag21aa", "wcag21aaa"])
    .analyze();
  expect(sourceAccessibility.violations).toEqual([]);
  await page.getByRole("menuitem", { name: "Paste image from clipboard" }).click();
  await expect(page.locator("#drop .thumb")).toBeVisible();
  await page.locator("#drop").click({ button: "right" });
  await page.getByRole("menuitem", { name: "Copy source image as PNG" }).click();
  await expect(page.getByRole("status")).toContainText("Source image copied as PNG");
  const copiedImageSize = await page.evaluate(async () => {
    const [item] = await navigator.clipboard.read();
    const image = await item.getType("image/png");
    const bitmap = await createImageBitmap(image);
    return [bitmap.width, bitmap.height];
  });
  expect(copiedImageSize).toEqual([4, 4]);
  await page.locator("#drop").focus();
  await page.keyboard.press("Shift+F10");
  await expect(sourceMenu).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(sourceMenu).toBeHidden();

  await expect(page.getByText("Performance", { exact: true })).toBeVisible();
  await expect(page.locator("#simplify")).toBeHidden();
  await expect(page.locator("#simplify")).toHaveValue("10");
  await expect(page.locator("#minArea")).toHaveValue("5");
  await page.getByText("Performance", { exact: true }).click();
  await expect(page.locator("#simplify")).toBeVisible();
  const redundantBox = await page.locator("#vectorPolish").boundingBox();
  expect(redundantBox?.width).toBeGreaterThanOrEqual(15);
  expect(redundantBox?.width).toBeLessThanOrEqual(18);
  await expect.poll(() => page.evaluate(() => JSON.parse(localStorage.getItem("img2svg-config")).version)).toBe(4);
  await page.getByText("Pre-processing", { exact: true }).click();
  await expect(page.locator("#preContrast")).toBeVisible();
  await expect(page.locator("#simplify")).toBeHidden();
  await page.getByText("Performance", { exact: true }).click();
  await page.locator("#simplify").press("Home");
  await page.locator("#minArea").press("Home");
  await page.locator("#vectorPolish").check();
  await page.locator("#resetPerformanceDefaults").click();
  await expect(page.locator("#simplify")).toHaveValue("10");
  await expect(page.locator("#minArea")).toHaveValue("5");
  await expect(page.locator("#vectorPolish")).not.toBeChecked();
  await page.getByRole("button", { name: "B&W" }).click();
  await expect(page.locator("#monochrome")).toBeChecked();
  await expect(page.locator("#colors")).toHaveValue("2");
  await page.getByRole("button", { name: "Greyscale" }).click();
  await expect(page.locator("#monochrome")).toBeChecked();
  await expect(page.locator("#colors")).toHaveValue("8");
  await page.getByRole("button", { name: "Balanced" }).click();
  await expect(page.locator("#monochrome")).not.toBeChecked();
  await page.locator("#resolution").press("Home");
  await page.locator("#colors").press("Home");
  await page.locator("#trace").click();
  await expect(page.locator("#downloads")).toBeVisible({ timeout: 120_000 });

  await page.locator(".toolbar-select").selectOption("3");
  await expect(page.locator("#compare")).toHaveClass(/zoomed/);
  await page.locator(".toolbar-fit-btn").click();
  await expect(page.locator("#compare")).not.toHaveClass(/zoomed/);

  const formatsHeading = await page.locator(".other-exports > h3").boundingBox();
  const scaleControls = await page.locator(".other-exports .export-scale").boundingBox();
  expect(formatsHeading).not.toBeNull();
  expect(scaleControls).not.toBeNull();
  expect(Math.abs((formatsHeading.x + formatsHeading.width / 2) - (scaleControls.x + scaleControls.width / 2))).toBeLessThan(2);
  await expect(page.locator(".other-exports .export-tile")).toHaveCount(10);

  const compareBox = await page.locator("#compare").boundingBox();
  expect(compareBox).not.toBeNull();
  await page.mouse.move(compareBox.x + compareBox.width * 0.75, compareBox.y + compareBox.height * 0.7);
  await expect(page.locator("#lens")).toBeVisible();
  await expect(page.locator(".lens-label")).toHaveText("3× zoom preview");
  await expect.poll(() => page.locator(".lens-img").evaluate((image) => image.complete && image.naturalWidth > 0)).toBe(true);
  const lensImageWidth = await page.locator(".lens-img").evaluate((image) => Number.parseFloat(getComputedStyle(image).width));
  expect(lensImageWidth).toBeGreaterThan(compareBox.width);
  const lensCapture = PNG.sync.read(await page.locator("#lens").screenshot());
  const lensCenter = (Math.floor(lensCapture.height / 2) * lensCapture.width + Math.floor(lensCapture.width / 2)) * 4;
  const lensCenterColor = [...lensCapture.data.subarray(lensCenter, lensCenter + 3)];
  expect(lensCenterColor).toEqual([39, 132, 208]);

  await page.locator("#previewSvg").click();
  const previewDialog = page.getByRole("dialog", { name: "SVG preview" });
  await expect(previewDialog).toBeVisible();
  const previewBackgrounds = await page.evaluate(() => {
    const canvas = getComputedStyle(document.querySelector("#result"));
    const modal = getComputedStyle(document.querySelector(".preview-modal-body"));
    return [canvas.backgroundColor, canvas.backgroundImage, modal.backgroundColor, modal.backgroundImage];
  });
  expect(previewBackgrounds[0]).toBe(previewBackgrounds[2]);
  expect(previewBackgrounds[1]).toBe(previewBackgrounds[3]);
  await page.getByRole("button", { name: "Close preview" }).click();

  const disclosure = page.locator("#shareDisclosure");
  const trigger = disclosure.locator(":scope > #shareTrigger");
  await trigger.click();
  await expect(page.getByRole("button", { name: "Copy SVG" })).toBeVisible();
  const popupBox = await page.locator("#shareActions").boundingBox();
  const triggerBox = await trigger.boundingBox();
  expect(popupBox).not.toBeNull();
  expect(triggerBox).not.toBeNull();
  expect(popupBox.y).toBeGreaterThanOrEqual(triggerBox.y + triggerBox.height);
  await page.screenshot({ path: testInfo.outputPath("share-desktop.png"), fullPage: true });

  const accessibility = await new AxeBuilder({ page })
    .withTags(["wcag2a", "wcag2aa", "wcag2aaa", "wcag21aa", "wcag21aaa"])
    .analyze();
  expect(accessibility.violations).toEqual([]);

  await expect(trigger).toHaveAttribute("aria-expanded", "true");
  await page.keyboard.press("Escape");
  await expect(page.locator("#shareActions")).toBeHidden();
  await expect(trigger).toBeFocused();
  await trigger.click();
  await page.locator(".hero h1").click();
  await expect(page.locator("#shareActions")).toBeHidden();
  await trigger.click();
  await page.mouse.click(2, 2);
  await expect(page.locator("#shareActions")).toBeHidden();
  await trigger.click();
  await page.getByRole("button", { name: "Close Share popup" }).click();
  await expect(page.locator("#shareActions")).toBeHidden();
  await expect(trigger).toBeFocused();
  await trigger.click();

  await page.getByRole("button", { name: "Copy SVG" }).click();
  await expect(page.getByRole("status")).toContainText("SVG copied");
  await expect(page.locator("#shareActions")).toBeVisible();
  expect(await page.evaluate(() => navigator.clipboard.readText())).toMatch(/^<svg\b/);

  await page.getByRole("button", { name: "Copy CSS" }).click();
  await expect(page.getByRole("status")).toContainText("CSS copied");
  expect(await page.evaluate(() => navigator.clipboard.readText())).toContain(
    "data:image/svg+xml;base64,",
  );

  await page.getByRole("button", { name: "Copy HTML" }).click();
  await expect(page.getByRole("status")).toContainText("HTML copied");
  expect(await page.evaluate(() => navigator.clipboard.readText())).toContain(
    "<!doctype html>",
  );

  await page.getByRole("button", { name: "Copy FireCraft Link" }).click();
  await expect(page.getByRole("status")).toContainText("FireCraft link copied");
  const directURL = await page.evaluate(() => navigator.clipboard.readText());
  expect(directURL).toMatch(/^https:\/\/aliasfoxkde\.github\.io\/FireCraft\/app\/#import-svg-b64=/);

  const qrButton = page.getByRole("button", { name: "QR Code" });
  await expect(qrButton).toBeEnabled();
  await qrButton.click();
  const dialog = page.getByRole("dialog", { name: "Scan to open in FireCraft Web" });
  await expect(dialog).toBeVisible();
  const qrDestination = await page.locator("#qrDestination").innerText();
  expect(qrDestination).toBe(directURL);

  const downloadPromise = page.waitForEvent("download");
  await page.getByRole("button", { name: "Download QR PNG" }).click();
  const download = await downloadPromise;
  const png = PNG.sync.read(await readFile(await download.path()));
  const decoded = jsQR(new Uint8ClampedArray(png.data), png.width, png.height, {
    inversionAttempts: "dontInvert",
  });
  expect(decoded?.data).toBe(directURL);

  await page.keyboard.press("Escape");
  await expect(dialog).toBeHidden();
  await expect(page.locator("#qrTrigger")).toBeFocused();

  await page.setViewportSize({ width: 390, height: 844 });
  await page.screenshot({ path: testInfo.outputPath("share-mobile.png"), fullPage: true });
  const shareBox = await page.locator("#shareActions").boundingBox();
  expect(shareBox).not.toBeNull();
  expect(shareBox.x).toBeGreaterThanOrEqual(0);
  expect(shareBox.x + shareBox.width).toBeLessThanOrEqual(390);
  const closeShare = page.getByRole("button", { name: "Close Share popup" });
  if (await closeShare.isVisible()) await closeShare.click();

  await page.locator("#file").setInputFiles(sample);
  await page.locator("#drop").click({ button: "right" });
  const sourceDownloadPromise = page.waitForEvent("download");
  await page.getByRole("menuitem", { name: "Download original image" }).click();
  const sourceDownload = await sourceDownloadPromise;
  const downloadedSource = await readFile(await sourceDownload.path());
  expect(createHash("sha256").update(downloadedSource).digest("hex")).toBe(
    createHash("sha256").update(await readFile(sample)).digest("hex"),
  );

  await context.setOffline(true);
  await page.reload();
  await expect(page.getByRole("heading", { name: "img2svg" })).toBeVisible();
  await context.setOffline(false);

  const largeImage = new PNG({ width: 1400, height: 900 });
  for (let y = 0; y < largeImage.height; y += 1) {
    for (let x = 0; x < largeImage.width; x += 1) {
      const offset = (y * largeImage.width + x) * 4;
      const foreground = x >= 500 && x < 900 && y >= 250 && y < 650;
      largeImage.data[offset] = foreground ? 220 : 255;
      largeImage.data[offset + 1] = foreground ? 35 : 255;
      largeImage.data[offset + 2] = foreground ? 45 : 255;
      largeImage.data[offset + 3] = 255;
    }
  }
  await page.locator("#file").setInputFiles({
    name: "high-resolution.png",
    mimeType: "image/png",
    buffer: PNG.sync.write(largeImage),
  });
  await expect(page.locator("#resolution")).toHaveAttribute("max", "1500");
  await expect(page.locator("#resolutionValue")).toHaveText("900 px");
  await expect(page.locator("#downloads")).toHaveClass(/\bhidden\b/);
  await page.locator("#resolution").press("Home");
  await page.locator("#colors").press("Home");
  await page.getByText("Gradient controls", { exact: true }).click();
  await page.locator("#gradientMode").selectOption("off");
  await page.locator("#trace").click();
  await expect(page.locator("#trace")).toBeEnabled({ timeout: 120_000 });
  await expect(page.locator("#downloads")).toBeVisible({ timeout: 120_000 });
  const tracedDownloadPromise = page.waitForEvent("download");
  await page.locator("#downloads").getByRole("button", { name: "Download", exact: true }).click();
  const tracedDownload = await tracedDownloadPromise;
  const tracedSvg = await readFile(await tracedDownload.path(), "utf8");
  expect(tracedSvg).toMatch(/viewBox="0 0 500 321"/);
  expect(externalRequests).toEqual([]);
});
