import { expect, test } from "@playwright/test";
import { readFile } from "node:fs/promises";

test("General settings starts open and collapses when another option opens", async ({ page }) => {
  await page.goto("/");

  const general = page.locator("details.general-settings");
  await expect(general).toHaveAttribute("open", "");
  for (const id of ["colors", "resolution", "smooth", "cleanup"]) {
    await expect(page.locator(`#${id}`)).toBeVisible();
  }

  await page.getByText("Performance", { exact: true }).click();
  await expect(page.locator("details.advanced").filter({ hasText: "Performance" })).toHaveAttribute("open", "");
  await expect(general).not.toHaveAttribute("open", "");
  await expect(page.locator("#colors")).toBeHidden();

  await page.getByText("⚙️ General", { exact: true }).click();
  await expect(general).toHaveAttribute("open", "");
  await expect(page.locator("#colors")).toBeVisible();
  await expect(page.locator("#tracer option[value=layered_color]")).toHaveText(/Layered Color · experimental/);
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
