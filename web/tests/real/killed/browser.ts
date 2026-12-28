import { test } from "@playwright/test";

test("a browser is started", async ({ page }) => {
  await page.goto("about:blank");
});
