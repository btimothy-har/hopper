import { type BrowserContext, test as base, expect, type Page } from "@playwright/test";
import { StandIn } from "./stand-in";

export { expect, type Page } from "@playwright/test";

const signIn = (context: BrowserContext, server: StandIn) =>
  context.addCookies([{ name: "hopper_session", value: server.newSession(), url: server.url }]);

/**
 * The app takes the machine's own font, and Linux's is wider than a Mac's. What is about room is tried with
 * a wide one, so that it holds on both: Verdana and DejaVu Sans are about as wide as each other.
 */
export const WIDE_FONT = 'body { font-family: Verdana, "DejaVu Sans", sans-serif !important; }';

/** Adds a style to the page that is open. The server's policy refuses a style tag, and allows this. */
export const addStyle = (page: Page, css: string) =>
  page.evaluate((css) => {
    const sheet = new CSSStyleSheet();
    sheet.replaceSync(css);
    document.adoptedStyleSheets.push(sheet);
  }, css);

/** What keeps to the width it is given. Longer things in it wrap, or scroll by themselves. */
const FRAMES = [
  ".view",
  ".page",
  ".page-head",
  ".page-body",
  ".split-list",
  ".session",
  ".session-about",
  ".from-the-end",
  ".from-the-start",
  ".posts",
  ".button",
].join();

/** Checks that nothing on the page is wider than there is room for. */
export async function expectToFit(page: Page, what: string): Promise<void> {
  // Without its styles, every long line runs off the screen, and that is not the page that a person sees. `--room`
  // is a named value of the app's stylesheet.
  await expect
    .poll(
      () =>
        page.evaluate(() => getComputedStyle(document.documentElement).getPropertyValue("--room")),
      `${what}: the page has no styles`,
    )
    .not.toBe("");
  // A class that is renamed must not turn this into a check of nothing.
  await expect.poll(() => page.locator(FRAMES).count()).toBeGreaterThan(1);
  const wide = await page.evaluate(
    (frames) =>
      [...document.querySelectorAll(frames)]
        .filter((part) => part.scrollWidth > part.clientWidth + 1)
        .map((part) => part.className),
    FRAMES,
  );
  expect(wide, what).toEqual([]);
}

/** Each test gets a server of its own, and a browser that is signed in to it unless the test says otherwise. */
export const test = base.extend<{ server: StandIn; signedIn: boolean }>({
  signedIn: [true, { option: true }],
  // biome-ignore lint/correctness/noEmptyPattern: Playwright reads the names of what a fixture needs from here
  server: async ({}, use) => {
    const server = new StandIn();
    await server.start();
    await use(server);
    await server.stop();
  },
  baseURL: ({ server }, use) => use(server.url),
  context: async ({ context, server, signedIn }, use) => {
    if (signedIn) await signIn(context, server);
    // A page goes on without a stylesheet that did not load, and what fails then says nothing of why.
    context.on("requestfailed", (request) => {
      if (request.resourceType() !== "stylesheet") return;
      console.log(`${request.url()} did not load: ${request.failure()?.errorText}`);
    });
    context.on("response", (response) => {
      if (response.request().resourceType() !== "stylesheet" || response.ok()) return;
      console.log(`${response.url()} did not load: ${response.status()}`);
    });
    await use(context);
  },
});
