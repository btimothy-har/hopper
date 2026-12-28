import { expect, expectToFit, type Page, test, WIDE_FONT } from "./stand";
import { FOREMAN, type Workspace } from "./workspace";

const REPO = "/work/repo";
const CHANNEL = 1;
const banner = (page: Page) => page.getByRole("region", { name: "Summary" });
const post = (page: Page, number: number) =>
  page
    .getByRole("list", { name: "Posts" })
    .locator("li")
    .filter({
      has: page.getByText(`Post number ${number}.`, { exact: true }),
    });
/** The line that folds it and opens it. */
const fold = (page: Page) => banner(page).getByRole("button");

const FIRST = "The shop runs on the new server, and nobody noticed the move.";
const SECOND = "The Foreman would delete the old wiki and asks whether you still need it (#12).";
const TWO = `${FIRST}\n\n${SECOND}`;
const AT = new Date(2026, 2, 4, 14, 5);

test.beforeEach(({ server }) => {
  server.workspace.addWorksite(REPO);
  for (let number = 1; number <= 120; number += 1) {
    server.workspace.post(CHANNEL, `Post number ${number}.`, FOREMAN);
  }
  read(server.workspace, 120);
});

function read(workspace: Workspace, through: number): void {
  const found = workspace.conversations.find(({ id }) => id === CHANNEL);
  if (found) found.read_through = through;
}

test("folded, it shows the beginning, and as of when", async ({ page, server }) => {
  await page.clock.setFixedTime(new Date(2026, 2, 4, 16, 0));
  server.workspace.summarise(CHANNEL, TWO, AT.getTime());
  await page.goto("/#/channels/1");
  await expect(fold(page)).toHaveAttribute("aria-expanded", "false");
  await expect(fold(page)).toHaveText(/^Summary\s*as of 14:05\s*The shop runs on the new server/);
  await expect(banner(page).getByRole("paragraph")).toHaveCount(0);

  // On a later day the time alone would be taken for today's.
  await page.clock.setFixedTime(new Date(2026, 2, 5, 9, 0));
  await page.reload();
  await expect(fold(page)).toContainText("as of yesterday");
  await page.clock.setFixedTime(new Date(2026, 2, 20, 9, 0));
  await page.reload();
  await expect(fold(page)).toContainText("as of Wednesday");
  await expect(fold(page)).toContainText("4 March");
});

for (const [what, text, paragraphs] of [
  ["one paragraph", FIRST, [FIRST]],
  ["two paragraphs", TWO, [FIRST, SECOND]],
] as const) {
  test(`opened, it shows ${what} whole, and as of when`, async ({ page, server }) => {
    server.workspace.summarise(CHANNEL, text);
    await page.goto("/#/channels/1");
    await fold(page).click();
    await expect(fold(page)).toHaveText("Summary");
    await expect(banner(page).getByRole("paragraph")).toHaveText([
      ...paragraphs,
      /^As of \d\d:\d\d$/,
    ]);
    for (const paragraph of paragraphs) {
      await expect(banner(page).getByText(paragraph)).toBeInViewport({ ratio: 1 });
    }
  });
}

test("a channel without a summary has no banner, and an archived one shows its last", async ({
  page,
  server,
}) => {
  const bare = server.workspace.addChannel(REPO, "bare");
  server.workspace.post(bare, "Hello.", FOREMAN);
  const answered = page.waitForResponse(`**/api/v1/channels/${bare}/summary`);
  await page.goto(`/#/channels/${bare}`);
  await answered;
  await expect(page.getByText("Hello.")).toBeVisible();
  await expect(banner(page)).toHaveCount(0);

  server.workspace.summarise(CHANNEL, TWO);
  const channel = server.workspace.conversations.find(({ id }) => id === CHANNEL);
  if (channel && "channel" in channel.about) channel.about.archived_at = Date.now();
  await page.goto("/#/channels/1");
  await expect(page.getByText("This channel is archived")).toBeVisible();
  await expect(fold(page)).toContainText(FIRST);
});

test("a new summary and the posts since arrive over the feed", async ({ page, server }) => {
  await page.goto("/#/channels/1");
  await expect(post(page, 120)).toBeVisible();
  await expect.poll(() => server.feeds.size).toBe(1);
  await expect(banner(page)).toHaveCount(0);

  server.workspace.summarise(CHANNEL, TWO);
  await fold(page).click();
  await expect(banner(page)).toContainText(/As of \d\d:\d\d$/);
  server.workspace.post(CHANNEL, "One more.", FOREMAN);
  await expect(banner(page)).toContainText("· 1 post since");
  server.workspace.post(CHANNEL, "And another.", FOREMAN);
  await expect(banner(page)).toContainText("· 2 posts since");
  server.workspace.summarise(CHANNEL, SECOND);
  await expect(banner(page)).not.toContainText(FIRST);
  await expect(banner(page)).toContainText(SECOND);
  await expect(banner(page)).not.toContainText("since");
});

test("each channel stays folded or open as it was left", async ({ page, server }) => {
  const other = server.workspace.addChannel(REPO, "other");
  server.workspace.post(other, "Hello.", FOREMAN);
  server.workspace.summarise(CHANNEL, TWO);
  server.workspace.summarise(other, SECOND);
  await page.goto("/#/channels/1");
  await fold(page).click();
  await page.goto(`/#/channels/${other}`);
  await expect(fold(page)).toContainText(SECOND);
  await expect(fold(page)).toHaveAttribute("aria-expanded", "false");
  await page.goto("/#/channels/1");
  await expect(fold(page)).toHaveAttribute("aria-expanded", "true");
  await page.reload();
  await expect(fold(page)).toHaveAttribute("aria-expanded", "true");
  await fold(page).click();
  await page.reload();
  await expect(fold(page)).toHaveAttribute("aria-expanded", "false");
});

test("a channel opens at its first unread post, also when its summary comes later", async ({
  page,
  server,
}) => {
  read(server.workspace, 80);
  server.workspace.summarise(CHANNEL, TWO);
  await page.addInitScript(() => localStorage.setItem("hopper:summary-open:1", "1"));
  let letGo = () => {};
  const held = new Promise<void>((done) => {
    letGo = done;
  });
  await page.route("**/api/v1/channels/1/summary", async (route) => {
    await held;
    await route.continue();
  });
  await page.goto("/#/channels/1");
  await expect(post(page, 120)).toBeVisible();
  // This browser keeps what is read in its place when something comes in above. Safari does not.
  await page.addStyleTag({ content: "* { overflow-anchor: none !important; }" });
  await page.evaluate(
    () => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))),
  );
  letGo();
  await expect(banner(page)).toBeVisible();
  await expect(page.getByText("New", { exact: true })).toBeInViewport({ ratio: 0.9 });
  await expect(post(page, 81)).toBeInViewport();
  // The end was on the screen until then, and nobody has read what comes before it.
  await expect(page.getByRole("button", { name: "40 unread" })).toBeVisible();
});

test("a summary that could not be read is not taken for none", async ({ page, server }) => {
  server.workspace.summarise(CHANNEL, TWO);
  // Once the feed is there the page reads everything again by itself, and here the button is to do it.
  await page.route("**/api/v1/changes*", (route) => route.abort());
  const summary = "**/api/v1/channels/1/summary";
  await page.route(summary, (route) => route.abort());
  await page.goto("/#/channels/1");
  await expect(page.getByText("The summary could not be read.")).toBeVisible();
  await page.unroute(summary);
  await page.getByRole("button", { name: "Read it again" }).click();
  await expect(fold(page)).toContainText(FIRST);
});

test("the longest summary fits with the largest text, and posts stay in sight", async ({
  page,
  server,
}) => {
  // 600 characters are the most that the server takes, and one word is wider than a phone.
  const wide = `${"mww".repeat(25)} ${"wide words and mww ".repeat(20)}`;
  const longest = `${wide.slice(0, 298)}.\n\n${wide.slice(0, 292)} The end.`.slice(0, 600);
  expect(longest).toHaveLength(600);
  server.workspace.summarise(CHANNEL, longest, AT.getTime());
  await page.addInitScript(() => {
    localStorage.setItem("hopper:text", "larger");
    localStorage.setItem("hopper:spacing", "roomy");
  });
  await page.goto("/#/channels/1");
  await page.addStyleTag({ content: WIDE_FONT });
  /** The banner's own parts keep to its width as well. */
  const fits = async (what: string) => {
    await expectToFit(page, what);
    const over = await banner(page).evaluate((part) =>
      [part, ...part.querySelectorAll("button, p, .summary-body, .summary-short, .summary-first")]
        .filter((one) => one.scrollWidth > one.clientWidth + 1)
        .map((one) => one.className || one.textContent),
    );
    expect(over, what).toEqual([]);
    const space = await page.locator(".from-the-end").boundingBox();
    expect(space?.height, `${what}: room for the posts`).toBeGreaterThan(100);
  };
  await expect(fold(page)).toBeVisible();
  await fits("folded");
  await fold(page).click();
  await fits("opened");
  // What has no room is a scroll away.
  const end = banner(page).getByText(/^As of/);
  await end.scrollIntoViewIfNeeded();
  await expect(end).toBeInViewport({ ratio: 1 });
});
