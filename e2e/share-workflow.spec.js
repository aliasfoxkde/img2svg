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
  page.on("request", (request) => {
    if (new URL(request.url()).origin !== "http://127.0.0.1:4173") {
      externalRequests.push(request.url());
    }
  });
  await context.grantPermissions(["clipboard-read", "clipboard-write"]);
  await page.goto("/");

  const clipboardSource = Buffer.from(await page.evaluate(async () => {
    const canvas = document.createElement("canvas");
    canvas.width = 4;
    canvas.height = 4;
    const context = canvas.getContext("2d");
    context.fillStyle = "#2784d0";
    context.fillRect(0, 0, 4, 4);
    const blob = await new Promise((resolve) => canvas.toBlob(resolve, "image/png"));
    await navigator.clipboard.write([new ClipboardItem({ "image/png": blob })]);
    return Array.from(new Uint8Array(await blob.arrayBuffer()));
  }));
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

  await expect(page.getByText("Optional parameters", { exact: true })).toBeVisible();
  await expect(page.locator("#simplify")).toBeHidden();
  await expect(page.locator("#simplify")).toHaveValue("10");
  await page.locator("#drop").click({ button: "right" });
  const clipboardDownloadPromise = page.waitForEvent("download");
  await page.getByRole("menuitem", { name: "Download original image" }).click();
  const clipboardDownload = await clipboardDownloadPromise;
  expect(createHash("sha256").update(await readFile(await clipboardDownload.path())).digest("hex")).toBe(
    createHash("sha256").update(clipboardSource).digest("hex"),
  );
  await page.locator("#resolution").press("Home");
  await page.locator("#colors").press("Home");
  await page.locator("#trace").click();
  await expect(page.locator("#downloads")).toBeVisible({ timeout: 120_000 });

  const disclosure = page.locator("#shareDisclosure");
  const trigger = disclosure.locator(":scope > #shareTrigger");
  await trigger.click();
  await expect(page.getByRole("button", { name: "Copy SVG" })).toBeVisible();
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

  await page.getByRole("button", { name: "Copy SVG" }).click();
  await expect(page.getByRole("status")).toContainText("SVG copied");
  expect(await page.evaluate(() => navigator.clipboard.readText())).toMatch(/^<svg\b/);

  await trigger.click();
  await page.getByRole("button", { name: "Copy CSS" }).click();
  await expect(page.getByRole("status")).toContainText("CSS copied");
  expect(await page.evaluate(() => navigator.clipboard.readText())).toContain(
    "data:image/svg+xml;base64,",
  );

  await trigger.click();
  await page.getByRole("button", { name: "Copy HTML" }).click();
  await expect(page.getByRole("status")).toContainText("HTML copied");
  expect(await page.evaluate(() => navigator.clipboard.readText())).toContain(
    "<!doctype html>",
  );

  await trigger.click();
  await page.getByRole("button", { name: "Copy FireCraft Link" }).click();
  await expect(page.getByRole("status")).toContainText("FireCraft link copied");
  const directURL = await page.evaluate(() => navigator.clipboard.readText());
  expect(directURL).toMatch(/^https:\/\/aliasfoxkde\.github\.io\/FireCraft\/app\/#import-svg-b64=/);

  await trigger.click();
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

  await page.locator("#file").setInputFiles(sample);
  await page.locator("#drop").click({ button: "right" });
  const sourceDownloadPromise = page.waitForEvent("download");
  await page.getByRole("menuitem", { name: "Download original image" }).click();
  const sourceDownload = await sourceDownloadPromise;
  const downloadedSource = await readFile(await sourceDownload.path());
  expect(createHash("sha256").update(downloadedSource).digest("hex")).toBe(
    createHash("sha256").update(await readFile(sample)).digest("hex"),
  );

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
  await expect(page.locator("#resolution")).toHaveAttribute("max", "700");
  await expect(page.locator("#resolutionValue")).toHaveText("700 px");
  await page.locator("#trace").click();
  await expect(page.locator("#downloads")).toBeVisible({ timeout: 120_000 });
  const tracedDownloadPromise = page.waitForEvent("download");
  await page.locator("#downloads").getByRole("button", { name: "Download", exact: true }).click();
  const tracedDownload = await tracedDownloadPromise;
  const tracedSvg = await readFile(await tracedDownload.path(), "utf8");
  expect(tracedSvg).toMatch(/viewBox="0 0 700 450"/);
  expect(externalRequests).toEqual([]);
});
