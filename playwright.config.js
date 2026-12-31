import { defineConfig } from "@playwright/test";

const baseURL = "http://127.0.0.1:4180";

export default defineConfig({
  testDir: "./e2e",
  // The WASM conversion and image-decode flows are CPU intensive. Serial
  // browser runs keep startup and resource-bound assertions deterministic.
  fullyParallel: false,
  workers: 1,
  reporter: [["list"], ["html", { outputFolder: "playwright-report", open: "never" }]],
  use: {
    baseURL,
    browserName: "chromium",
    headless: true,
    viewport: { width: 1280, height: 900 },
    trace: "retain-on-failure",
  },
  webServer: {
    command: "python3 -m http.server 4180 --bind 127.0.0.1 --directory crates/web/dist",
    url: baseURL,
    reuseExistingServer: !process.env.CI,
    timeout: 30_000,
  },
});
