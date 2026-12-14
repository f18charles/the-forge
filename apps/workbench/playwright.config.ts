import { defineConfig, devices } from "@playwright/test";

/**
 * Browser-engine proof for the workbench (spec 11, item 3).
 *
 * Chromium is not WebView2 or WebKitGTK: these tests prove the UI logic and
 * the Vite bundle in a real browser engine, not the Tauri webviews. The
 * Ubuntu CI job covers WebKitGTK boot separately.
 */
export default defineConfig({
  testDir: "./tests",
  timeout: 120_000,
  expect: { timeout: 30_000 },
  fullyParallel: false,
  workers: 1,
  retries: process.env.CI ? 1 : 0,
  reporter: [
    ["list"],
    ["json", { outputFile: "test-results/playwright.json" }],
  ],
  use: {
    baseURL: "http://127.0.0.1:5174",
    trace: "retain-on-failure",
    screenshot: "only-on-failure",
    viewport: { width: 1440, height: 900 },
  },
  projects: [
    {
      name: "chromium",
      use: {
        ...devices["Desktop Chrome"],
        channel: process.env.PLAYWRIGHT_CHANNEL || undefined,
      },
    },
  ],
  webServer: {
    command: process.env.CI
      ? "pnpm exec vite preview --host 127.0.0.1 --port 5174 --strictPort"
      : "pnpm dev:ui",
    url: "http://127.0.0.1:5174",
    reuseExistingServer: !process.env.CI,
    timeout: 120_000,
  },
});
