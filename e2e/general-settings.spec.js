import { expect, test } from "@playwright/test";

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

  await page.getByText("General", { exact: true }).click();
  await expect(general).toHaveAttribute("open", "");
  await expect(page.locator("#colors")).toBeVisible();
});
