import { readSample } from "../prototype/walkthroughs";
import { make, REPO } from "./make-walkthrough";
import { addStyle, expect, expectToFit, type Page, test, WIDE_FONT } from "./stand";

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

test("the list beside the board finds a walkthrough by a word", async ({ page, server }) => {
  for (const folder of [REPO, "/work/other"]) server.workspace.addWorksite(folder);
  await page.goto("/#/?walkthroughs=1");
  const heads = page.locator(".beside").getByRole("heading", { level: 2 });
  await expect(page.getByText("No walkthroughs yet")).toBeVisible();
  await expect(heads).toHaveCount(0);

  make(server, SAMPLE, "Keep the tea");
  make(server, readSample("tidy-cli"), "A tool for photos");
  await page.goto("about:blank");
  await page.goto("/");
  await page.getByRole("button", { name: "Walkthroughs" }).click();
  // A worksite that has none is left out.
  await expect(heads).toHaveText([/repo$/]);
  const found = page.locator(".beside").getByRole("link");
  await expect(found).toHaveText([/^W2 tidy asks/, /^W1 Hold the stock/]);
  await addStyle(page, WIDE_FONT);
  await expectToFit(page, "the list");

  await page.getByRole("searchbox").fill("photos");
  await expect(found).toHaveText([/^W2 tidy asks/]);
  await page.getByRole("searchbox").fill("nowhere");
  await expect(page.getByText("Nothing found")).toBeVisible();
  await page.getByRole("searchbox").fill("packet");
  await found.click();
  await expect(open(page)).toHaveText(TITLES[0] ?? "");

  // Back to the list, and then to the board alone.
  await page.goBack();
  await expect(found).toHaveCount(2);
  await page.getByRole("button", { name: "Close the walkthroughs" }).click();
  await expect(page.getByRole("searchbox")).toHaveCount(0);
});

test("the list of walkthroughs takes the place of the agents, and gives it back", async ({
  page,
  server,
}, { project }) => {
  test.skip(project.name === "phone", "A phone shows one thing at a time.");
  make(server, SAMPLE);
  await page.goto("/");
  await page.getByRole("button", { name: "Agents" }).click();
  await expect(page.locator(".beside:visible")).toHaveCount(1);
  await page.getByRole("button", { name: "Walkthroughs" }).click();
  await expect(page.getByRole("searchbox")).toBeVisible();
  await expect(page.locator(".beside:visible")).toHaveCount(1);
  await page.keyboard.press("Tab");
  await page.getByRole("button", { name: "Walkthroughs", exact: true }).click();
  await expect(page.getByRole("searchbox")).toHaveCount(0);
  await expect(page.locator(".beside:visible")).toHaveCount(1);
});
