import { readSample } from "../prototype/walkthroughs";
import { make, REPO } from "./make-walkthrough";
import { addStyle, expect, expectToFit, type Page, test, WIDE_FONT } from "./stand";
import { OPERATOR } from "./workspace";

const SAMPLE = readSample("hold-stock");
const TITLES = SAMPLE.stops.map(({ title }) => title);
const AT = `worksite=${encodeURIComponent(REPO)}`;
const open = (page: Page) => page.locator(".stops").getByRole("heading", { level: 2 });
const foot = (page: Page, name: string) =>
  page.locator(".stops-foot").getByRole("link", { name, exact: true });

const bar = (page: Page, name: string | RegExp) =>
  page.locator(".page-head .tabs").getByRole("button", { name });

test("a walkthrough is read from the first stop to the last, and then all that changed", async ({
  page,
  server,
}) => {
  make(server, SAMPLE, "Keep the tea");
  await page.goto(`/#/tickets/1?${AT}`);
  await page.getByRole("link", { name: "W1 Hold the stock while somebody pays" }).click();
  for (const title of TITLES) {
    await expect(open(page)).toHaveText(title);
    await expect(page.locator(".stop-things > *").first()).toBeVisible();
    await expectToFit(page, title);
    if (title !== TITLES.at(-1)) await foot(page, "Next").click();
  }
  // The last stop is the end. The diff is beside the stops, and has the whole width.
  await expect(page.locator(".stops-foot").getByRole("link")).toHaveText(["Back"]);
  await expect(page.locator(".stops-story li")).toHaveCount(TITLES.length);
  await bar(page, "Diff").click();
  await expect(page).toHaveURL(/#\/walkthroughs\/1\/diff\?/);
  await expect(bar(page, "Diff")).toHaveAttribute("aria-pressed", "true");
  await expect(page.getByRole("region", { name: "Stops" })).toHaveCount(0);
  await expect(page.getByRole("heading", { level: 2 })).toHaveText([
    "Not in any stop",
    "In a stop",
  ]);
  await expectToFit(page, "the diff");

  const missed = page.getByRole("region", { name: "Not in any stop" });
  await expect(missed.locator(".file-path")).toHaveText([
    "migrations/0007_holds.sql",
    "src/checkout/pay.test.ts",
    "src/jobs/nightly.ts",
    "src/settings.ts",
  ]);
  await expect(missed.getByText("create table holds (")).toBeVisible();

  const shown = page.getByRole("region", { name: "In a stop" });
  await expect(shown.locator(".line")).toHaveCount(0);
  await shown.getByRole("button", { name: /pay\.ts/ }).click();
  await expect(shown.getByText("if (!isHeld(order.id, Date.now())) {")).toBeVisible();
  await shown.getByRole("link", { name: "Stop 3" }).first().click();
  await expect(open(page)).toHaveText("No hold, no charge");

  // The way out is where it was opened, however many stops were read, and also after the page was loaded again.
  await page.reload();
  await page.getByRole("link", { name: "Back", exact: true }).first().click();
  await expect(page).toHaveURL(/#\/tickets\/1\?/);
});

test("the keyboard alone goes through a walkthrough", async ({ page, server }) => {
  await page.goto(make(server, SAMPLE)(1));
  await expect(open(page)).toHaveText(TITLES[0] ?? "");
  await foot(page, "Next").focus();
  await page.keyboard.press("Enter");
  // What is read next begins at the title.
  await expect(open(page)).toBeFocused();
  await expect(open(page)).toHaveText(TITLES[1] ?? "");
  for (const title of TITLES.slice(2)) {
    await page.keyboard.press("ArrowRight");
    await expect(open(page)).toHaveText(title);
  }
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("ArrowLeft");
  await expect(open(page)).toHaveText(TITLES.at(-2) ?? "");
  // The diff is none of the stops, and leads back to the one that was open.
  await bar(page, "Diff").press("Enter");
  await expect(page.getByRole("region", { name: "Not in any stop" })).toBeVisible();
  await page.keyboard.press("ArrowLeft");
  await expect(page).toHaveURL(/\/diff\?/);
  await bar(page, "Stops").press("Enter");
  await expect(open(page)).toHaveText(TITLES.at(-2) ?? "");
});

test("on a phone the name of a file is on one line, with the rest under it", async ({
  page,
  server,
}, { project }) => {
  test.skip(project.name !== "phone", "A wide screen has room for all of it in one row.");
  const address = make(server, SAMPLE);
  for (const [at, path] of [
    ["diff", "migrations/0007_holds.sql"],
    [3, "src/checkout/pay.ts"],
  ] as const) {
    await page.goto(address(at));
    const head = page.getByRole("region", { name: path }).first().locator("header");
    const name = head.locator(".file-path");
    await expect(name).toContainText(path);
    const height = (part: HTMLElement) => part.getBoundingClientRect().height;
    const line = (part: HTMLElement) => Number.parseFloat(getComputedStyle(part).lineHeight);
    const lines = (await name.evaluate(height)) / (await name.evaluate(line));
    // What the agent calls it may stand over the path.
    const own = await name.locator(".file-name").count();
    expect(Math.round(lines), path).toBe(1 + own);
    const under = await name.evaluate((part) => part.getBoundingClientRect().bottom);
    for (const rest of [".file-changed", ".comment-button"]) {
      const top = await head.locator(rest).evaluate((part) => part.getBoundingClientRect().top);
      expect(top, rest).toBeGreaterThanOrEqual(under);
    }
  }
});

test("a walkthrough in which no file changed has no diff", async ({ page, server }) => {
  const kept = (SAMPLE.changes ?? []).map((file) => ({ ...file, kind: "unchanged" as const }));
  const address = make(server, { ...SAMPLE, changes: kept });
  await page.goto(address(1));
  await expect(page.locator(".page-head .tabs button")).toHaveText(["Stops", /^Comments/]);
  await page.goto(address("diff"));
  await expect(page.getByText("No file changed here")).toBeVisible();
  await page.getByRole("link", { name: "Open the first stop" }).click();
  await expect(open(page)).toHaveText(TITLES[0] ?? "");
});

for (const [font, style] of [
  ["its own font", ""],
  ["a wide font", WIDE_FONT],
] as const) {
  test(`the bar and the foot fit on a narrow phone with the largest text in ${font}`, async ({
    page,
    server,
  }) => {
    await page.setViewportSize({ width: 320, height: 568 });
    await page.addInitScript(() => localStorage.setItem("hopper:text", "larger"));
    const address = make(server, SAMPLE);
    server.workspace.walkthroughs.say(REPO, 1, OPERATOR, { on: "stop", stop: 2 }, "See here.");
    await page.goto(address(5));
    await expect(bar(page, "Comments 1 new")).toBeVisible();
    await addStyle(page, style);
    await expectToFit(page, "the last stop");
    await page.getByRole("button", { name: "Comment on stop 5" }).click();
    await page.getByRole("textbox", { name: "Comment on stop 5" }).fill("Good");
    await page.getByRole("button", { name: "Save" }).click();
    await expect(foot(page, "Comments")).toBeVisible();
    await expectToFit(page, "the last stop with something to send");
    for (const name of ["Stops", "Diff", /^Comments/]) {
      await bar(page, name).click();
      await expect(bar(page, name)).toBeInViewport({ ratio: 1 });
      const isCut = (button: HTMLElement) => button.scrollWidth > button.clientWidth;
      expect(await bar(page, name).evaluate(isCut), `${name} is cut`).toBe(false);
    }
  });
}

test("on a phone the list of stops opens from the foot", async ({ page, server }, { project }) => {
  test.skip(project.name !== "phone", "A wide screen shows the list at all times.");
  await page.goto(make(server, SAMPLE)(3));
  const other = page.getByRole("link", { name: "1 Two people could buy the last packet" });
  await expect(other).toBeHidden();
  await page.getByRole("button", { name: "3 of 5 Show all stops" }).click();
  await other.click();
  await expect(open(page)).toHaveText("Two people could buy the last packet");
  await expect(page.getByRole("link", { name: "2 A hold ends by itself" })).toBeHidden();
});

test("a walkthrough leads to the newest of its ticket, which has both in its list", async ({
  page,
  server,
}) => {
  const first = make(server, { ...SAMPLE, title: "A first look" }, "Keep the tea");
  await page.goto(first(2));
  await expect(open(page)).toBeVisible();
  await expect(page.getByText("a newer one")).toHaveCount(0);
  make(server, SAMPLE, "Keep the tea");
  await page.reload();
  await expect(page.getByText("There's a newer one: W2")).toBeVisible();
  await page.getByRole("link", { name: "W2" }).click();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(/^W2 Hold the stock/);
  await expect(page.getByText("a newer one")).toHaveCount(0);

  await page.goto(`/#/tickets/1?${AT}`);
  const list = page.getByRole("region", { name: "Walkthroughs" });
  await expect(list.getByRole("link")).toHaveText([/^W2 Hold the stock/, /^W1 A first look/]);
});

test("the five newest are shown, and the rest in place, in the section and at the ticket", async ({
  page,
  server,
}) => {
  for (let count = 1; count <= 7; count++) make(server, { ...SAMPLE, title: `Look ${count}` });
  const place = { on: "stop", stop: 1 } as const;
  for (const number of [1, 2, 2, 7]) {
    server.workspace.walkthroughs.say(REPO, number, OPERATOR, place, "See here.");
  }
  for (const address of ["/#/walkthroughs", `/#/tickets/1?${AT}`]) {
    await page.goto(address);
    const entries = page.locator(".walkthrough-list a");
    await expect(entries).toHaveCount(5);
    await expect(entries.first()).toHaveText(/^W7 Look 7.*\d{2}:\d{2}.*1 new comments$/);
    await expect(entries.last()).toHaveText(/^W3 /);
    // What is hidden is not silent.
    await page.getByRole("button", { name: "View more 3 new comments" }).press("Enter");
    await expect(entries).toHaveCount(7);
    await expect(entries.nth(5)).toBeFocused();
    await expect(entries.nth(5)).toHaveText(/^W2 .*2 new comments$/);
    await expect(page.getByRole("button", { name: /^View more/ })).toHaveCount(0);
  }
  await page.goto("/#/walkthroughs");
  await page.reload();
  await expect(page.locator(".walkthrough-list a")).toHaveCount(5);
  await page.getByRole("searchbox").fill("packet");
  await expect(page.locator(".walkthrough-list a")).toHaveCount(7);
});

test("there is more space between two walkthroughs than within one", async ({ page, server }) => {
  for (const title of ["One", "Two"]) make(server, { ...SAMPLE, title });
  await page.goto("/#/walkthroughs");
  const titles = page.locator(".walkthrough-title");
  await expect(titles).toHaveCount(2);
  const top = async (part: string, at: number) => {
    const box = await page.locator(part).nth(at).boundingBox();
    if (!box) throw new Error(`${part} is not drawn`);
    return { from: box.y, to: box.y + box.height };
  };
  const title = await top(".walkthrough-title", 0);
  const time = await top(".walkthrough-time", 0);
  const next = await top(".walkthrough-title", 1);
  expect(time.from - title.to).toBeLessThan(4);
  expect(next.from - time.to).toBeGreaterThan(20);
});

test("a number in a post leads to the walkthrough", async ({ page, server }) => {
  make(server, SAMPLE, "Keep the tea");
  const line = server.workspace.tickets[0]?.conversation_id ?? 0;
  server.workspace.post(line, "Ready to read: W1.");
  await page.goto(`/#/tickets/1?${AT}`);
  await page.getByRole("link", { name: "W1", exact: true }).click();
  await expect(open(page)).toHaveText(TITLES[0] ?? "");
});

test("the section has every worksite's walkthroughs, and finds one by a word", async ({
  page,
  server,
}) => {
  const { workspace } = server;
  for (const folder of [REPO, "/work/none", "/work/other"]) workspace.addWorksite(folder);
  await page.goto("/#/walkthroughs");
  const heads = page.getByRole("heading", { level: 2 });
  await expect(page.getByText("No walkthroughs yet")).toBeVisible();
  await expect(heads).toHaveCount(0);

  const sales = readSample("sales-pipeline");
  make(server, sales, "Count once", "/work/other");
  make(server, SAMPLE, "Keep the tea");
  make(server, readSample("tidy-cli"), "A tool for photos");
  make(server, SAMPLE, "Keep the tea");
  await page.reload();
  // In the order of the worksites, and not of their walkthroughs. One that has none is left out.
  await expect(heads).toHaveText([/repo$/, /other$/]);
  const found = page.locator(".walkthrough-list a");
  const titles = ["W3 Hold the stock while somebody pays", "W2 tidy asks before it renames"];
  titles.push("W1 Hold the stock while somebody pays", "W1 A sale is counted once, on its own day");
  // The title and the time, and nothing else.
  await expect(found).toHaveText(titles.map((title) => new RegExp(`^${title} ?\\S.{8,40}$`)));
  await addStyle(page, WIDE_FONT);
  await expectToFit(page, "the list");

  const search = page.getByRole("searchbox");
  await search.fill("nowhere");
  await expect(page.getByText("Nothing found")).toBeVisible();
  await search.fill("packet");
  await expect(found).toHaveText([/^W3/, /^W1/]);
  await search.fill("sale");
  await expect(heads).toHaveText([/other$/]);
  await found.click();
  await expect(open(page)).toHaveText(sales.stops[0]?.title ?? "");
  await page.goBack();
  await expect(found).toHaveCount(4);
});

test("the entry of the section is marked and has the number of unread comments", async ({
  page,
  server,
}, { project }) => {
  const lists: string[] = [];
  page.on("request", (request) => {
    if (/\/walkthroughs\?/.test(request.url())) lists.push(new URL(request.url()).search);
  });
  make(server, SAMPLE);
  make(server, SAMPLE, "Another", "/work/other");
  for (const worksite of [REPO, REPO, "/work/other"]) {
    const place = { on: "stop", stop: 1 } as const;
    server.workspace.walkthroughs.say(worksite, 1, OPERATOR, place, "See here.");
  }
  await page.goto("/");
  const entry = page
    .getByRole("navigation", { name: "Sections" })
    .locator("a", { hasText: "Walk" });
  await expect(entry).toHaveText("Walkthroughs3 unread");
  await expect(page.locator('.sections [aria-current="page"]')).toHaveText(/^Board/);
  // No list is read for it. The count is read again when the live feed connects, which may be before or after this.
  expect(new Set(lists)).toEqual(new Set(["?limit=1"]));

  await entry.click();
  await expect(entry).toHaveAttribute("aria-current", "page");
  await page.getByRole("link", { name: /^W1 .* 2 new comments$/ }).click();
  await expect(open(page)).toBeVisible();
  // A phone has no room for the sections while one reads, and their mark is there all the same.
  await expect(entry).toBeVisible({ visible: project.name !== "phone" });
  await expect(page.locator('.sections [aria-current="page"]')).toHaveText(/^Walkthroughs/);
});

const shows = (page: Page) => page.locator(".page-head .shows");
const PULLS = [12, 13, 15].map((number) => `https://git.example/shop/pulls/${number}`);
const COMMITS = { kind: "commits", from: "5".repeat(40), to: "7".repeat(40) } as const;

for (const pulls of [PULLS.slice(0, 1), PULLS]) {
  test(`the head leads to the pull requests that a walkthrough shows: ${pulls.length}`, async ({
    page,
    server,
  }, { project }) => {
    await page.goto(make(server, { ...SAMPLE, shows: { ...COMMITS, pulls } })(1));
    const links = shows(page).getByRole("link");
    await expect(links).toHaveText(["PR #12", "PR #13", "PR #15"].slice(0, pulls.length));
    for (const [index, pull] of pulls.entries()) {
      await expect(links.nth(index)).toHaveAttribute("href", pull);
      await expect(links.nth(index)).toHaveAttribute("target", "_blank");
      await expect(links.nth(index)).toBeInViewport({ ratio: 1 });
    }
    await expect(bar(page, /^Comments/)).toBeInViewport({ ratio: 1 });
    await expectToFit(page, "the pull requests");
    const title = await page.locator(".page-head h1").boundingBox();
    const row = await shows(page).boundingBox();
    const isBelow = (row?.y ?? 0) >= (title?.y ?? 0) + (title?.height ?? 0);
    expect(isBelow, "they have a row of their own").toBe(project.name === "phone");
    // They are there wherever one is in the walkthrough.
    await bar(page, "Diff").click();
    await expect(links).toHaveCount(pulls.length);
  });
}

test("work in progress has the pull requests of its ticket, once there are any", async ({
  page,
  server,
}) => {
  const { workspace } = server;
  const asked = page.waitForResponse(/\/tickets\/1\?/);
  await page.goto(make(server, { ...SAMPLE, shows: { kind: "work", from: "5".repeat(40) } })(1));
  await asked;
  await expect(open(page)).toBeVisible();
  await expect(shows(page)).toHaveCount(0);
  workspace.act(REPO, 1, { action: "promote" });
  workspace.act(REPO, 1, { action: "claim" });
  workspace.act(REPO, 1, { action: "finish", text: "Done.", pull: PULLS[0] ?? null });
  await expect(shows(page)).toHaveText("PR #12");
  await expect(shows(page).getByRole("link")).toHaveAttribute("href", PULLS[0] ?? "");
});

test("code as it stands has no pull request, no diff and no word of a change", async ({
  page,
  server,
}) => {
  const changes = (SAMPLE.changes ?? []).map((file) => ({ ...file, kind: "unchanged" as const }));
  const still = { ...COMMITS, to: COMMITS.from, pulls: [] };
  const address = make(server, { ...SAMPLE, changes, shows: still });
  await page.goto(address(1));
  await expect(open(page)).toBeVisible();
  await expect(shows(page)).toHaveCount(0);
  await expect(bar(page, "Diff")).toHaveCount(0);
  for (const stop of TITLES.keys()) {
    await page.goto(address(stop + 1));
    await expect(page.locator(".stop-things > *").first()).toBeVisible();
    await expect(page.getByText("Unchanged", { exact: true })).toHaveCount(0);
    await expectToFit(page, `stop ${stop + 1}`);
  }
});

test("beside what changed, a file that did not is marked", async ({ page, server }) => {
  const changes = (SAMPLE.changes ?? []).map((file) =>
    file.path === "src/checkout/pay.ts" ? { ...file, kind: "unchanged" as const } : file,
  );
  await page.goto(make(server, { ...SAMPLE, changes })(3));
  const file = page.getByRole("region", { name: "src/checkout/pay.ts" });
  await expect(file.getByText("Unchanged", { exact: true })).toBeVisible();
  await expect(file.locator(".file-size")).toHaveCount(0);
  await expectToFit(page, "a file that did not change");
});

test("one from before says nothing of what it shows", async ({ page, server }) => {
  await page.goto(make(server, SAMPLE)(1));
  await expect(open(page)).toBeVisible();
  await expect(shows(page)).toHaveCount(0);
});
