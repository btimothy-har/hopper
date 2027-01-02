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

test("a walkthrough is read from the first stop to all that changed", async ({ page, server }) => {
  make(server, SAMPLE, "Keep the tea");
  await page.goto(`/#/tickets/1?${AT}`);
  await page.getByRole("link", { name: "W1 Hold the stock while somebody pays" }).click();
  for (const title of TITLES) {
    await expect(open(page)).toHaveText(title);
    await expect(page.locator(".stop-things > *").first()).toBeVisible();
    await expectToFit(page, title);
    await foot(page, title === TITLES.at(-1) ? "Diff" : "Next").click();
  }
  await expect(open(page)).toHaveText("Diff");
  await expect(page.locator(".stop-words")).toHaveText("4 files aren't in any stop.");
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
  for (const title of [...TITLES.slice(2), "Diff"]) {
    await page.keyboard.press("ArrowRight");
    await expect(open(page)).toHaveText(title);
  }
  await page.keyboard.press("ArrowRight");
  await expect(open(page)).toHaveText("Diff");
  await page.keyboard.press("ArrowLeft");
  await expect(open(page)).toHaveText(TITLES.at(-1) ?? "");
});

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

test("an older walkthrough leads to the newest of its ticket", async ({ page, server }) => {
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
  await expect(list.getByRole("link", { name: /^W2/ })).toBeVisible();
  await expect(list.getByRole("link", { name: /^W1/ })).toBeHidden();
  await list.getByText("Older walkthroughs").click();
  await expect(list.getByRole("link", { name: /^W1/ })).toBeVisible();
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
  const found = page.locator(".walkthroughs a.row:visible");
  const titles = [/^W3 Hold the stock/, /^W2 tidy asks/, /^W1 A sale/];
  await expect(found).toHaveText(titles);
  await page.getByText("Older walkthroughs").click();
  await expect(found).toHaveText([/^W3 Hold/, /^W1 Hold the stock.*older than W3$/, /^W2/, /^W1/]);
  await addStyle(page, WIDE_FONT);
  await expectToFit(page, "the list");

  const search = page.getByRole("searchbox");
  await search.fill("nowhere");
  await expect(page.getByText("Nothing found")).toBeVisible();
  // What was looked for is not folded away.
  await search.fill("packet");
  await expect(found).toHaveText([/^W3/, /^W1/]);
  await search.fill("sale");
  await expect(heads).toHaveText([/other$/]);
  await found.click();
  await expect(open(page)).toHaveText(sales.stops[0]?.title ?? "");
  await page.goBack();
  await expect(found).toHaveCount(3);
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
  // No list is read for it.
  expect(lists).toEqual(["?limit=1"]);

  await entry.click();
  await expect(entry).toHaveAttribute("aria-current", "page");
  await page.getByRole("link", { name: /^W1 .* 2 unread$/ }).click();
  await expect(open(page)).toBeVisible();
  // A phone has no room for the sections while one reads, and their mark is there all the same.
  await expect(entry).toBeVisible({ visible: project.name !== "phone" });
  await expect(page.locator('.sections [aria-current="page"]')).toHaveText(/^Walkthroughs/);
});
