import { defineConfig } from "@playwright/test";
import { shared } from "../../../playwright.config";

// It is in a process group of its own, so nobody who ends `killed.spec.ts` ends this too. That test holds the other end
// of the input, which closes with it. The workers read this file as well: they have a channel to the run and are in its
// group.
if (!process.send) {
  process.stdin.once("close", () => process.kill(-process.pid, "SIGKILL")).resume();
}

/** The runs that `killed.spec.ts` starts and kills, a file each. */
export default defineConfig({
  ...shared,
  testDir: ".",
  testMatch: ["run.ts", "browser.ts"],
  outputDir: "../../../node_modules/.cache/playwright-killed",
  // One, where the shared ones would make a run in each.
  projects: [{ name: "killed" }],
  timeout: 60_000,
});
