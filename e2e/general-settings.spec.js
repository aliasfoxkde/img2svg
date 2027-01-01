import { expect, test } from "@playwright/test";
import { readFile } from "node:fs/promises";

test("General settings starts collapsed and remains exclusive with other options", async ({ page }) => {
  await page.goto("/");

  const general = page.locator("details.general-settings");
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
  await expect(page.locator(".source-drop-wrap #editInput")).toBeAttached();
  await expect(page.locator(".source-drop-wrap .drop")).toHaveCSS("min-height", "144px");
  const edit = page.getByRole("button", { name: "Edit source image" });
  await expect(edit).toBeVisible();
  await expect(edit).toHaveText("");
  await expect(edit).toHaveCSS("width", "40px");
  await expect(edit.locator("svg")).toHaveAttribute("width", "22");
  await expect(page.locator(".source-drop-wrap #drop")).toBeVisible();
  const sourceRandom = page.getByRole("button", { name: "Load random sample" });
  await expect(sourceRandom).toBeVisible();
  await expect(sourceRandom).toHaveCSS("width", "40px");
  await expect(sourceRandom.locator("svg")).toHaveAttribute("width", "22");
  await expect(page.locator("details.general-settings")).not.toHaveAttribute("open");
  await expect(sourceRandom).toBeEnabled({ timeout: 20_000 });
  const initialSample = await page.locator("#drop strong").innerText();
  await sourceRandom.click();
  await expect(page.locator("#drop strong")).not.toHaveText(initialSample, { timeout: 20_000 });
  await expect(page.locator("details.general-settings > summary .summary-icon")).toHaveCSS("color", "rgb(251, 191, 36)");
  await expect(page.locator(".hero-actions .desktop-action-label").first()).toBeHidden();
});

test("desktop header keeps its labels and each panel has an independent accordion", async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.goto("/");

  await expect(page.locator(".hero-actions .desktop-action-label").first()).toBeVisible();
  await expect(page.locator(".hero-actions .version-picker .desktop-action-label")).toHaveText("Version");
  await expect(page.locator(".hero-actions .history-toggle .desktop-action-label")).toHaveText("History");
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
