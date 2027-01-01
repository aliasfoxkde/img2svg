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
    Object.defineProperty(window, "Worker", { configurable: true, value: undefined });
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
  const menuStyle = await sourceMenu.evaluate((element) => ({
    background: getComputedStyle(element).backgroundColor,
    width: element.getBoundingClientRect().width,
    shadow: getComputedStyle(element).boxShadow,
  }));
  expect(menuStyle.background).not.toBe("rgba(0, 0, 0, 0)");
  expect(menuStyle.width).toBeGreaterThan(180);
  expect(menuStyle.shadow).not.toBe("none");
  const sourceAccessibility = await new AxeBuilder({ page })
    .withTags(["wcag2a", "wcag2aa", "wcag2aaa", "wcag21aa", "wcag21aaa"])
    .analyze();
  expect(sourceAccessibility.violations).toEqual([]);
  await page.getByRole("menuitem", { name: "Paste image from clipboard" }).click();
  await expect(page.locator("#drop .thumb")).toBeVisible();
  await page.locator("#editInput").click();
  const editorDialog = page.getByRole("dialog", { name: "Edit input image" });
  await expect(editorDialog).toBeVisible();
  const editorClose = page.getByRole("button", { name: "Close editor" });
  const editorBox = await editorDialog.boundingBox();
  const closeBox = await editorClose.boundingBox();
  expect(editorBox).not.toBeNull();
  expect(closeBox).not.toBeNull();
  expect(closeBox.x + closeBox.width).toBeGreaterThan(editorBox.x + editorBox.width - 48);
  expect(closeBox.y).toBeLessThan(editorBox.y + 54);
  await editorClose.click();
  await expect(page.locator(".editor-backdrop")).not.toHaveClass(/\bopen\b/);
  await page.locator("#editInput").click();
  await page.locator(".editor-backdrop").click({ position: { x: 8, y: 8 } });
  await expect(page.locator(".editor-backdrop")).not.toHaveClass(/\bopen\b/);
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
  await page.getByText("Performance", { exact: true }).click();
  await page.locator(".sample-library > summary").click();
  await expect(page.locator(".sample-card")).toHaveCount(26);
  await page.getByRole("button", { name: /Spring bird/ }).click();
  await expect(page.locator("#drop")).toContainText("Spring bird · Flat color illustration");
  await page.getByText("Performance", { exact: true }).click();
  await expect(page.locator("#simplify")).toHaveValue("10");
  await page.getByText("Performance", { exact: true }).click();
  await page.getByRole("button", { name: "B&W" }).click();
  await expect(page.locator("#monochrome")).toBeChecked();
  await expect(page.locator("#colors")).toHaveValue("2");
  await page.getByRole("button", { name: "Greyscale" }).click();
  await expect(page.locator("#monochrome")).toBeChecked();
  await expect(page.locator("#colors")).toHaveValue("8");
  await page.getByRole("button", { name: "Balanced" }).click();
  await expect(page.locator("#monochrome")).not.toBeChecked();
  await page.getByText("Color controls", { exact: true }).click();
  await expect(page.locator("#recoverCheckerboard")).not.toBeChecked();
  await page.locator("#recoverCheckerboard").check();
  await page.locator("#quantizer").selectOption("oklab");
  await expect.poll(() => page.evaluate(() => {
    const config = JSON.parse(localStorage.getItem("img2svg-config"));
    return [config.settings.recover_checkerboard, config.settings.quantizer];
  })).toEqual([true, "oklab"]);
  await page.getByRole("button", { name: "Reset color controls" }).click();
  await expect(page.locator("#recoverCheckerboard")).not.toBeChecked();
  await expect(page.locator("#quantizer")).toHaveValue("histogram");
  const outlinedImage = await page.evaluate(() => {
    const canvas = document.createElement("canvas");
    canvas.width = 120;
    canvas.height = 80;
    const context = canvas.getContext("2d");
    const image = context.createImageData(canvas.width, canvas.height);
    for (let y = 0; y < canvas.height; y += 1) {
      for (let x = 0; x < canvas.width; x += 1) {
        const inFrame = x >= 10 && x < 110 && y >= 10 && y < 70;
        const border = inFrame && (x < 14 || x >= 106 || y < 14 || y >= 66);
        const color = border ? [0, 0, 0] :
          x < 44 && y >= 14 && y < 66 ? [220, 20, 20] :
          x < 76 && y >= 14 && y < 66 ? [20, 40, 220] :
          x < 106 && y >= 14 && y < 66 ? [20, 180, 60] : [245, 245, 245];
        const offset = (y * canvas.width + x) * 4;
        image.data.set([...color, 255], offset);
      }
    }
    context.putImageData(image, 0, 0);
    return canvas.toDataURL("image/png").split(",")[1];
  });
  await page.locator("#file").setInputFiles({
    name: "outlined-color-blocks.png",
    mimeType: "image/png",
    buffer: Buffer.from(outlinedImage, "base64"),
  });
  await page.locator("details.general-settings > summary").click();
  await expect(page.locator("#colors")).toHaveAttribute("max", "5");
  await page.locator("#colors").press("Home");
  await expect(page.locator("#colors")).toHaveValue("2");
  await page.locator("#colors").press("End");
  await expect(page.locator("#colors")).toHaveValue("5");
  await page.locator("#resolution").press("Home");
  await page.locator("#trace").click();
  await expect(page.locator("#downloads")).toBeVisible({ timeout: 120_000 });
  await expect(page.locator("#svgSizeEstimate")).toContainText("Estimated SVG file size:");
  await page.locator("#historyToggle").click();
  const historyDialog = page.getByRole("dialog", { name: "History" });
  await expect(historyDialog).toBeVisible();
  await expect(historyDialog.locator(".history-entry")).toHaveCount(1);
  await historyDialog.locator(".history-open").click();
  await expect(historyDialog).toBeHidden();
  await expect(page.locator("#downloads")).toBeVisible();
  await page.locator("#shareTrigger").click();
  await page.getByRole("button", { name: "Copy SVG" }).click();
  const outlinedSvg = await page.evaluate(() => navigator.clipboard.readText());
  const outlinePixels = await page.evaluate(async (svg) => {
    const image = new Image();
    image.src = `data:image/svg+xml;base64,${btoa(unescape(encodeURIComponent(svg)))}`;
    await image.decode();
    const canvas = document.createElement("canvas");
    canvas.width = image.naturalWidth;
    canvas.height = image.naturalHeight;
    const context = canvas.getContext("2d");
    context.drawImage(image, 0, 0);
    const isBlack = (x, y) => [...context.getImageData(x, y, 1, 1).data].slice(0, 3).every((channel) => channel < 32);
    return [isBlack(12, 40), isBlack(60, 12)];
  }, outlinedSvg);
  expect(outlinedSvg).toContain('fill="#000000"');
  expect(outlinePixels).toEqual([true, true]);

  await page.locator(".toolbar-select").selectOption("5");
  await expect(page.locator("#compare")).toHaveClass(/zoomed/);
  await expect(page.locator("#compare")).toHaveCSS("--zoom", "5");
  const panToggle = page.getByRole("button", { name: "Pan preview" });
  await expect(panToggle).toBeEnabled();
  await panToggle.click();
  await expect(panToggle).toHaveAttribute("aria-pressed", "true");
  await page.evaluate(() => {
    const compare = document.querySelector("#compare");
    compare.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true, pointerId: 31, pointerType: "touch", button: 0, clientX: 100, clientY: 120 }));
    window.dispatchEvent(new PointerEvent("pointermove", { bubbles: true, pointerId: 31, pointerType: "touch", button: 0, clientX: 122, clientY: 131 }));
    window.dispatchEvent(new PointerEvent("pointerup", { bubbles: true, pointerId: 31, pointerType: "touch", button: 0, clientX: 122, clientY: 131 }));
  });
  await expect.poll(() => page.locator("#compare").evaluate((element) => element.style.getPropertyValue("--pan-x"))).toBe("22px");
  await page.locator(".toolbar-fit-btn").click();
  await expect(page.locator("#compare")).not.toHaveClass(/zoomed/);
  await expect(panToggle).toHaveAttribute("aria-pressed", "false");

  await page.locator(".toolbar-select").selectOption("4");
  await page.evaluate(() => {
    const compare = document.querySelector("#compare");
    compare.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true, pointerId: 32, pointerType: "mouse", button: 1, clientX: 100, clientY: 120 }));
    window.dispatchEvent(new PointerEvent("pointermove", { bubbles: true, pointerId: 32, pointerType: "mouse", button: 1, clientX: 114, clientY: 128 }));
    window.dispatchEvent(new PointerEvent("pointerup", { bubbles: true, pointerId: 32, pointerType: "mouse", button: 1, clientX: 114, clientY: 128 }));
  });
  await expect.poll(() => page.locator("#compare").evaluate((element) => element.style.getPropertyValue("--pan-y"))).toBe("8px");
  await page.locator(".toolbar-fit-btn").click();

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
  expect(lensCenterColor.every((channel, index) => Math.abs(channel - [20, 180, 60][index]) <= 1)).toBe(true);

  await page.locator("#previewSvg").click();
  const previewDialog = page.getByRole("dialog", { name: "SVG preview" });
  await expect(previewDialog).toBeVisible();
  const previewModalBox = await previewDialog.boundingBox();
  const previewCloseBox = await previewDialog.getByRole("button", { name: "Close preview" }).boundingBox();
  expect(previewModalBox).not.toBeNull();
  expect(previewCloseBox).not.toBeNull();
  expect(previewCloseBox.y).toBeLessThan(previewModalBox.y + 20);
  expect(previewModalBox.x + previewModalBox.width - previewCloseBox.x - previewCloseBox.width).toBeLessThan(20);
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
  const encodedSvg = new URL(directURL).hash.match(/(?:#|&)import-svg-b64=([^&]*)/);
  expect(encodedSvg).not.toBeNull();
  const decodedSvg = Buffer.from(encodedSvg[1], "base64url").toString("utf8");
  expect(decodedSvg).toBe(outlinedSvg);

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

  for (const width of [320, 390, 768]) {
    await page.setViewportSize({ width, height: 844 });
    const mobileLayout = await page.evaluate(() => {
      const rect = (selector) => {
        const element = document.querySelector(selector);
        const box = element?.getBoundingClientRect();
        return box && { left: box.left, right: box.right, top: box.top, bottom: box.bottom, width: box.width, height: box.height };
      };
      return {
        viewport: window.innerWidth,
        documentWidth: document.documentElement.scrollWidth,
        title: rect(".hero h1"),
        tagline: rect(".hero .tagline"),
        heroActions: rect(".hero-actions"),
        previewCard: rect(".preview-card"),
        previewToolbar: rect(".preview-card .preview-toolbar"),
        overflowing: [...document.querySelectorAll("body *")].map((element) => {
          const box = element.getBoundingClientRect();
          return { tag: element.tagName, className: typeof element.className === "string" ? element.className : "", id: element.id, right: Math.round(box.right), width: Math.round(box.width) };
        }).filter((element) => element.right > window.innerWidth + 1).slice(-12),
      };
    });
    expect(mobileLayout.documentWidth, `horizontal overflow at ${width}px: ${JSON.stringify(mobileLayout.overflowing)}`).toBeLessThanOrEqual(width);
    expect(mobileLayout.tagline.width, `compressed tagline at ${width}px`).toBeGreaterThan(100);
    expect(mobileLayout.heroActions.left, `header icons overlap title at ${width}px`).toBeGreaterThanOrEqual(mobileLayout.title.right - 2);
    expect(mobileLayout.previewToolbar.left, `preview toolbar outside card at ${width}px`).toBeGreaterThanOrEqual(mobileLayout.previewCard.left);
    expect(mobileLayout.previewToolbar.right, `preview toolbar outside card at ${width}px`).toBeLessThanOrEqual(mobileLayout.previewCard.right);
    expect(mobileLayout.previewToolbar.top, `preview toolbar sits within preview card at ${width}px`).toBeLessThan(mobileLayout.previewCard.bottom);
  }
  await page.setViewportSize({ width: 390, height: 844 });
  await page.screenshot({ path: testInfo.outputPath("share-mobile.png"), fullPage: true });
  const shareBox = await page.locator("#shareActions").boundingBox();
  expect(shareBox).not.toBeNull();
  expect(shareBox.x).toBeGreaterThanOrEqual(0);
  expect(shareBox.x + shareBox.width).toBeLessThanOrEqual(390);
  const closeShare = page.getByRole("button", { name: "Close Share popup" });
  if (await closeShare.isVisible()) await closeShare.click();

  await page.getByRole("tab", { name: "Source Image" }).click();
  await page.locator("#file").setInputFiles(sample);
  await page.locator("#drop").click({ button: "right" });
  const sourceDownloadPromise = page.waitForEvent("download");
  await page.getByRole("menuitem", { name: "Download original image" }).click();
  const sourceDownload = await sourceDownloadPromise;
  const downloadedSource = await readFile(await sourceDownload.path());
  expect(createHash("sha256").update(downloadedSource).digest("hex")).toBe(
    createHash("sha256").update(await readFile(sample)).digest("hex"),
  );

  const precachedUrls = await page.evaluate(async () => {
    const names = await caches.keys();
    return (await Promise.all(names.map(async (name) => {
      const requests = await (await caches.open(name)).keys();
      return requests.map((request) => request.url);
    }))).flat();
  });
  expect(precachedUrls).toContain("http://127.0.0.1:4180/");
  expect(precachedUrls.some((url) => /styles-[\da-f]+\.css$/.test(url))).toBe(true);
  expect(precachedUrls.some((url) => /img2svg-web-[\da-f]+\.js$/.test(url))).toBe(true);
  expect(precachedUrls.some((url) => /img2svg-web-[\da-f]+_bg\.wasm$/.test(url))).toBe(true);
  await context.setOffline(true);
  await page.reload();
  await expect(page.locator("#sample")).toBeVisible();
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
  await page.locator("details.general-settings > summary").click();
  await expect(page.locator("#resolution")).toHaveAttribute("max", "1500");
  await expect(page.locator("#resolutionValue")).toHaveText("900 px");
  await expect(page.locator("#downloads")).toHaveClass(/\bhidden\b/);
  await page.locator("#resolution").press("Home");
  await expect(page.locator("#resolution")).toHaveValue("500");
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

test("mobile panels switch after tracing and controls stay on compact single rows", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/");
  const sourceTab = page.getByRole("tab", { name: "Source Image" });
  const previewTab = page.getByRole("tab", { name: "Vector Preview" });
  const general = page.locator("details.general-settings");
  await expect(general).not.toHaveAttribute("open", "");
  await expect(page.locator("details.general-settings > summary")).toBeVisible();
  await expect(sourceTab).toHaveAttribute("aria-selected", "true");
  await expect(page.locator("#sourcePanel")).toBeVisible();
  await expect(page.locator("#vectorPanel")).toBeHidden();

  await previewTab.click();
  await expect(page.locator("#vectorPanel")).toBeVisible();
  await expect(page.locator("#sourcePanel")).toBeHidden();
  await sourceTab.focus();
  await page.keyboard.press("ArrowRight");
  await expect(previewTab).toBeFocused();
  await expect(previewTab).toHaveAttribute("aria-selected", "true");
  await page.keyboard.press("Home");
  await expect(sourceTab).toBeFocused();
  await sourceTab.click();
  await expect(page.locator("#sourcePanel")).toBeVisible();

  await page.locator("#historyToggle").click();
  await expect(page.getByRole("dialog", { name: "History" })).toBeVisible();
  await page.getByRole("button", { name: "Close history" }).click();
  await expect(page.getByRole("dialog", { name: "History" })).toBeHidden();

  await page.evaluate(() => {
    const pointer = (type, clientX, clientY) => new PointerEvent(type, {
      bubbles: true,
      pointerId: 71,
      pointerType: "touch",
      clientX,
      clientY,
    });
    document.documentElement.dispatchEvent(pointer("pointerdown", innerWidth - 1, 220));
    document.documentElement.dispatchEvent(pointer("pointerup", innerWidth - 126, 226));
  });
  await expect(page.locator("#historyDrawer")).toHaveClass(/\bopen\b/);
  await expect(page.locator("#historyDrawer")).toHaveAttribute("aria-hidden", "false");
  await page.getByRole("button", { name: "Close history" }).click();
  await expect(page.locator("#historyDrawer")).not.toHaveClass(/\bopen\b/);

  const trace = page.locator("#trace");
  await expect(trace).toBeEnabled({ timeout: 20_000 });
  await trace.click();
  await expect(previewTab).toHaveAttribute("aria-selected", "true", { timeout: 90_000 });
  await expect(page.locator("#vectorPanel")).toBeVisible();
  await expect(page.locator("#afterImage")).toBeVisible();
  const exportGrid = page.locator(".other-exports .export-row");
  await expect(exportGrid.locator(":scope > .export-tile")).toHaveCount(10);
  const exportRows = await exportGrid.locator(":scope > .export-tile").evaluateAll((tiles) => {
    const tops = [...new Set(tiles.map((tile) => Math.round(tile.getBoundingClientRect().top)))];
    return { columns: getComputedStyle(tiles[0].parentElement).gridTemplateColumns.split(" ").length, rows: tops.length };
  });
  expect(exportRows).toEqual({ columns: 5, rows: 2 });

  const layout = await page.evaluate(() => ({
    width: document.documentElement.scrollWidth,
    viewport: innerWidth,
    presetHeight: document.querySelector(".preset-row").getBoundingClientRect().height,
    presetScrollbar: getComputedStyle(document.querySelector(".preset-row")).scrollbarWidth,
    actionHeight: document.querySelector(".hero-actions").getBoundingClientRect().height,
    actionFontSize: getComputedStyle(document.querySelector("#trace")).fontSize,
    columns: getComputedStyle(document.querySelector(".other-exports .export-row")).gridTemplateColumns.split(" ").length,
    footerDirection: getComputedStyle(document.querySelector(".app-footer")).flexDirection,
    footerBrandTop: document.querySelector(".footer-brand").getBoundingClientRect().top,
    footerLinksTop: document.querySelector(".footer-links").getBoundingClientRect().top,
    headerPosition: getComputedStyle(document.querySelector(".hero-actions")).position,
    headerControlCount: document.querySelector(".hero-actions").children.length,
    actionButtonTops: ["#trace", "#sample", "#detect"].map((selector) => document.querySelector(selector).getBoundingClientRect().top),
  }));
  expect(layout.width).toBeLessThanOrEqual(layout.viewport);
  expect(layout.columns).toBe(5);
  expect(layout.presetHeight).toBeLessThan(52);
  expect(layout.presetScrollbar).toBe("none");
  expect(layout.actionHeight).toBeLessThan(52);
  expect(Number.parseFloat(layout.actionFontSize)).toBeGreaterThanOrEqual(11);
  expect(layout.footerDirection).toBe("row");
  expect(Math.abs(layout.footerLinksTop - layout.footerBrandTop)).toBeLessThan(4);
  expect(layout.headerPosition).toBe("absolute");
  expect(layout.headerControlCount).toBe(5);
  expect(Math.max(...layout.actionButtonTops) - Math.min(...layout.actionButtonTops)).toBeLessThan(2);

  await page.setViewportSize({ width: 320, height: 720 });
  const narrowLayout = await page.evaluate(() => ({
    width: document.documentElement.scrollWidth,
    viewport: innerWidth,
    columns: getComputedStyle(document.querySelector(".other-exports .export-row")).gridTemplateColumns.split(" ").length,
    footerDirection: getComputedStyle(document.querySelector(".app-footer")).flexDirection,
  }));
  expect(narrowLayout.width).toBeLessThanOrEqual(narrowLayout.viewport);
  expect(narrowLayout.columns).toBe(5);
  expect(narrowLayout.footerDirection).toBe("row");
});

test("installed PWA launch files enter the local source pipeline", async ({ page }, testInfo) => {
  const appOrigin = new URL(testInfo.project.use.baseURL).origin;
  const externalRequests = [];
  let appDocumentNavigations = 0;
  page.on("framenavigated", (frame) => {
    if (frame === page.mainFrame() && frame.url().startsWith(appOrigin)) appDocumentNavigations += 1;
  });
  page.on("request", (request) => {
    if (new URL(request.url()).origin !== appOrigin) externalRequests.push(request.url());
  });
  const manifest = JSON.parse(await readFile("crates/web/manifest.webmanifest", "utf8"));
  expect(manifest.file_handlers?.[0]?.accept?.["image/*"]).toContain(".png");
  expect(manifest.file_handlers?.[0]?.accept?.["image/svg+xml"]).toContain(".svg");
  await page.addInitScript(() => {
    localStorage.setItem("img2svg-config", JSON.stringify({
      version: 4,
      settings: { quantizer: "oklab", gradient_mode: "off", quantize_k: 2 },
    }));
    Object.defineProperty(window, "launchQueue", {
      configurable: true,
      value: { setConsumer(consumer) { window.__img2svgLaunchConsumer = consumer; } },
    });
  });
  await page.goto("/");
  await page.waitForFunction(() => navigator.serviceWorker.controller !== null);
  await page.waitForLoadState("networkidle");
  expect(appDocumentNavigations).toBe(1);
  const workerState = await page.evaluate(async () => {
    const registration = await navigator.serviceWorker.ready;
    return {
      activeScript: registration.active?.scriptURL,
      caches: await caches.keys(),
    };
  });
  expect(workerState.activeScript).toContain("/sw.js");
  expect(workerState.caches).toContain("img2svg-rust-pwa-v6");
  await page.waitForFunction(() => typeof window.__img2svgLaunchConsumer === "function");
  // Let the first-run sample finish before simulating an OS file launch. This
  // exercises launch handling after startup work and avoids racing two sources.
  await expect(page.locator("#status")).toContainText("Recommended settings loaded", { timeout: 30_000 });
  await page.evaluate(async () => {
    const source = '<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24"><rect width="24" height="24" fill="#e44332"/></svg>';
    const file = new File([source], "opened-from-os.svg", { type: "image/svg+xml" });
    await window.__img2svgLaunchConsumer({ files: [{ getFile: async () => file }] });
  });
  await expect(page.locator("#drop")).toContainText("opened-from-os.svg");
  await expect(page.locator("#drop .thumb")).toBeVisible();
  await page.getByText("Color controls", { exact: true }).click();
  await page.locator("#quantizer").selectOption("oklab");
  await page.locator("#trace").click();
  await expect(page.locator("#downloads")).toBeVisible({ timeout: 120_000 });
  expect(externalRequests).toEqual([]);
});

test("image picker remains available when PWA launchQueue is unsupported", async ({ page }) => {
  await page.addInitScript(() => {
    Object.defineProperty(window, "launchQueue", { configurable: true, value: undefined });
  });
  await page.goto("/");
  await expect(page.locator("#file")).toHaveCount(1);
  await expect(page.locator("#drop")).toBeVisible();
});
