import { expect, expectToFit, type Page, test, WIDE_FONT } from "./stand";
import { FOREMAN, type Workspace } from "./workspace";

const REPO = "/work/repo";
const CHANNEL = 1;
const banner = (page: Page) => page.getByRole("region", { name: "Summary" });
const points = (page: Page, name: string) =>
  banner(page).getByRole("list", { name }).getByRole("button");
const post = (page: Page, number: number) =>
  page
    .getByRole("list", { name: "Posts" })
    .locator("li")
    .filter({
      has: page.getByText(`Post number ${number}.`, { exact: true }),
    });
/** The line that folds it and opens it. */
const fold = (page: Page) => banner(page).getByRole("button").first();

type Parts = Parameters<Workspace["summarise"]>[1];

const PARTS: Parts = {
  context: "The move to the new server.",
  waiting: [
    { text: "Which night shall the shop move?", post: 12 },
    { text: "May the old wiki go?", post: 115 },
  ],
  recap: [{ text: "The website runs on the new server.", post: 118 }],
  decided: [
    { text: "Mail stays where it is.", post: 110 },
    { text: "Orders before 2016 are dropped.", post: 90 },
  ],
};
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

test("folded, one line says how many things wait, the first of them, and as of when", async ({
  page,
  server,
}) => {
  await page.clock.setFixedTime(new Date(2026, 2, 4, 16, 0));
  server.workspace.summarise(CHANNEL, PARTS, AT.getTime());
  await page.goto("/#/channels/1");
  await expect(fold(page)).toHaveAttribute("aria-expanded", "false");
  await expect(fold(page)).toHaveText(
    /^2 waiting on you\s*as of 14:05\s*Which night shall the shop move\?$/,
  );
  await expect(banner(page).getByRole("list")).toHaveCount(0);

  // On a later day the time alone would be taken for today's.
  await page.clock.setFixedTime(new Date(2026, 2, 5, 9, 0));
  await page.reload();
  await expect(fold(page)).toContainText("as of yesterday");
  await page.clock.setFixedTime(new Date(2026, 2, 20, 9, 0));
  await page.reload();
  await expect(fold(page)).toContainText("as of Wednesday");
  await expect(fold(page)).toContainText("4 March");

  server.workspace.summarise(CHANNEL, { ...PARTS, waiting: [] });
  await expect(fold(page)).toContainText("Nothing waits on you");
  await expect(fold(page)).toContainText("The move to the new server.");
  await fold(page).click();
  await expect(banner(page).getByText("Nothing waits on you.")).toBeVisible();
});

test("opened, it has the context, what waits, a recap, and the decisions behind one line", async ({
  page,
  server,
}) => {
  server.workspace.summarise(CHANNEL, PARTS);
  await page.goto("/#/channels/1");
  await fold(page).click();
  await expect(fold(page)).toHaveText("The move to the new server.");
  await expect(banner(page).getByRole("heading")).toHaveText(["Waiting on you", "Recap"]);
  const texts = (name: string) => points(page, name).locator("span:first-child");
  await expect(texts("Waiting on you")).toHaveText(PARTS.waiting.map(({ text }) => text));
  await expect(texts("Recap")).toHaveText(PARTS.recap.map(({ text }) => text));
  await expect(points(page, "Decisions")).toHaveCount(0);

  const decisions = banner(page).getByRole("button", { name: "2 decisions hold" });
  await decisions.click();
  await expect(texts("Decisions")).toHaveText(PARTS.decided.map(({ text }) => text));
  await decisions.click();
  await expect(points(page, "Decisions")).toHaveCount(0);
});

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

  server.workspace.summarise(CHANNEL, PARTS);
  const channel = server.workspace.conversations.find(({ id }) => id === CHANNEL);
  if (channel && "channel" in channel.about) channel.about.archived_at = Date.now();
  await page.goto("/#/channels/1");
  await expect(page.getByText("This channel is archived")).toBeVisible();
  await expect(fold(page)).toContainText("2 waiting on you");
});

test("a point leads to its post, also far back, and marks it", async ({
  page,
  server,
  isMobile,
}) => {
  server.workspace.summarise(CHANNEL, PARTS);
  await page.goto("/#/channels/1");
  await expect(post(page, 120)).toBeInViewport();
  await expect(post(page, 12)).toHaveCount(0);
  await fold(page).click();
  await points(page, "Waiting on you").first().click();
  await expect(post(page, 12)).toBeInViewport();
  await expect(post(page, 12)).toHaveAttribute("aria-current", "true");
  await expect(fold(page)).toHaveAttribute("aria-expanded", String(!isMobile));

  // Another one takes the mark, and the same one leads there again.
  if (isMobile) await fold(page).click();
  await points(page, "Waiting on you").last().click();
  await expect(post(page, 115)).toBeInViewport();
  await expect(page.locator("[aria-current=true]")).toHaveCount(1);
  await post(page, 60).scrollIntoViewIfNeeded();
  await expect(post(page, 115)).not.toBeInViewport();
  if (isMobile) await fold(page).click();
  await points(page, "Waiting on you").last().click();
  await expect(post(page, 115)).toBeInViewport();
});

test("older posts that cannot be read are said, and the next click tries again", async ({
  page,
  server,
  isMobile,
}) => {
  server.workspace.summarise(CHANNEL, PARTS);
  await page.goto("/#/channels/1");
  await fold(page).click();
  const older = "**/api/v1/conversations/1/posts?before=*";
  await page.route(older, (route) => route.abort());
  await points(page, "Waiting on you").first().click();
  await expect(page.getByRole("alert")).toBeInViewport();
  await page.unroute(older);
  if (isMobile) await fold(page).click();
  await points(page, "Waiting on you").first().click();
  await expect(post(page, 12)).toBeInViewport();
});

test("a new summary and the posts since arrive over the feed", async ({ page, server }) => {
  await page.goto("/#/channels/1");
  await expect(post(page, 120)).toBeVisible();
  await expect.poll(() => server.feeds.size).toBe(1);
  await expect(banner(page)).toHaveCount(0);

  server.workspace.summarise(CHANNEL, PARTS);
  await fold(page).click();
  await expect(banner(page)).toContainText(/As of \d\d:\d\d$/);
  server.workspace.post(CHANNEL, "One more.", FOREMAN);
  await expect(banner(page)).toContainText("· 1 post since");
  server.workspace.post(CHANNEL, "And another.", FOREMAN);
  await expect(banner(page)).toContainText("· 2 posts since");
  server.workspace.summarise(CHANNEL, { ...PARTS, waiting: PARTS.waiting.slice(1) });
  await expect(points(page, "Waiting on you")).toHaveCount(1);
  await expect(banner(page)).not.toContainText("since");
});

test("each channel stays folded or open as it was left", async ({ page, server }) => {
  const other = server.workspace.addChannel(REPO, "other");
  server.workspace.post(other, "Hello.", FOREMAN);
  server.workspace.summarise(CHANNEL, PARTS);
  server.workspace.summarise(other, { ...PARTS, waiting: [], recap: [], decided: [] });
  await page.goto("/#/channels/1");
  await fold(page).click();
  await page.goto(`/#/channels/${other}`);
  await expect(fold(page)).toContainText("Nothing waits on you");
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
  server.workspace.summarise(CHANNEL, PARTS);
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
  server.workspace.summarise(CHANNEL, PARTS);
  // Once the feed is there the page reads everything again by itself, and here the button is to do it.
  await page.route("**/api/v1/changes*", (route) => route.abort());
  const summary = "**/api/v1/channels/1/summary";
  await page.route(summary, (route) => route.abort());
  await page.goto("/#/channels/1");
  await expect(page.getByText("The summary could not be read.")).toBeVisible();
  await page.unroute(summary);
  await page.getByRole("button", { name: "Read it again" }).click();
  await expect(fold(page)).toContainText("2 waiting on you");
});

const line = (start: string, post: number) => ({
  text: `${start} ${"wide words and mww ".repeat(8)}`.slice(0, 119).padEnd(120, "?"),
  post,
});
const many = (count: number, start: string) =>
  Array.from({ length: count }, (_, index) => line(`${start} ${index + 1}`, index + 1));

test("the longest summary fits with the largest text, and posts stay in sight", async ({
  page,
  server,
}) => {
  server.workspace.summarise(
    CHANNEL,
    {
      context: line("About", 1).text,
      waiting: many(40, "Waits"),
      recap: many(6, "Recap"),
      decided: many(12, "Decided"),
    },
    AT.getTime(),
  );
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
      [part, ...part.querySelectorAll("button, .summary-body, .summary-short")]
        .filter((one) => one.scrollWidth > one.clientWidth + 1)
        .map((one) => one.className || one.textContent),
    );
    expect(over, what).toEqual([]);
    const space = await page.locator(".from-the-end").boundingBox();
    expect(space?.height, `${what}: room for the posts`).toBeGreaterThan(100);
  };
  await expect(fold(page)).toContainText("40 waiting on you");
  await fits("folded");
  await fold(page).click();
  await fits("opened");
  await banner(page).getByRole("button", { name: "12 decisions hold" }).click();
  await expect(points(page, "Decisions")).toHaveCount(12);
  await fits("with its decisions");
  await points(page, "Decisions").last().scrollIntoViewIfNeeded();
  await expect(points(page, "Decisions").last()).toBeInViewport();
});
