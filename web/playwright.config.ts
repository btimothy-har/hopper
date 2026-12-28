import { fileURLToPath } from "node:url";
import { defineConfig, devices, type PlaywrightTestConfig } from "@playwright/test";
import { findBrowser } from "./tests/find-browser";

const { defaultBrowserType: _phone, ...phone } = devices["iPhone 15"];

const browser = {
  executablePath: fileURLToPath(new URL("tests/browser.sh", import.meta.url)),
  // Every worker reads this file, so that the id is its own.
  env: {
    ...process.env,
    HOPPER_TEST_BROWSER: findBrowser(),
    HOPPER_TEST_WORKER: String(process.pid),
  } as Record<string, string>,
};

/** What both suites share: this one, and the one against the real binary. */
export const shared: PlaywrightTestConfig = {
  forbidOnly: !!process.env.CI,
  reporter: "line",
  use: {
    launchOptions: browser,
    trace: "off",
  },
  projects: [
    { name: "desktop", use: { viewport: { width: 1280, height: 800 } } },
    { name: "phone", use: phone },
  ],
};

export default defineConfig(shared, {
  testDir: "tests/browser",
  outputDir: "node_modules/.cache/playwright",
  globalSetup: "./tests/browser/build.ts",
});
