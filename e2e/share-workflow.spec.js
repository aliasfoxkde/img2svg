import AxeBuilder from "@axe-core/playwright";
import { expect, test } from "@playwright/test";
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
  await page.locator("#file").setInputFiles(sample);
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
  await page.getByRole("button", { name: "QR Code" }).click();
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
  expect(externalRequests).toEqual([]);
});
