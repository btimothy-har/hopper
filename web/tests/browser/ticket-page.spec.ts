import { expect, expectToFit, type Page, test, WIDE_FONT } from "./stand";
import type { StandIn } from "./stand-in";
import { FOREMAN, OPERATOR } from "./workspace";

const REPO = "/work/repo";
const AT = `worksite=${encodeURIComponent(REPO)}`;
const TITLE = "#1 Keep the basket when somebody signs in again after a while";
const ALONE = `/#/tickets/1?${AT}&alone=1`;

const ticket = (page: Page) => page.getByRole("region", { name: TITLE });
// The ticket's own: an agent's panel under it has one by the same name.
const out = (page: Page) => ticket(page).getByRole("link", { name: "Open on a page of its own" });
const back = (page: Page) => ticket(page).getByRole("link", { name: "Back" });
const closing = (page: Page) => page.getByRole("link", { name: "Close the ticket" });
const beside = (page: Page) => page.locator(".beside:not([hidden])");

/** A ticket with more said in it than fits on a screen, and a channel that names it. */
function fill({ workspace }: StandIn) {
  workspace.addWorksite(REPO);
  workspace.addAgent(REPO, OPERATOR);
  workspace.addAgent(REPO, FOREMAN);
  workspace.file(
    { worksite: REPO, title: TITLE.slice(3), body: "Merge both.", labels: [], parent: null },
    FOREMAN,
  );
  const talk = workspace.conversations.find(({ about }) => "ticket" in about && about.ticket === 1);
  if (!talk) throw new Error("the ticket has no conversation");
  for (let number = 1; number <= 40; number += 1) {
    workspace.post(talk.id, `Post number ${number}.`, FOREMAN);
  }
  workspace.post(1, "See #1.", FOREMAN);
  return talk;
}

/** Where a ticket opens beside something: the address, and what has to be there again after the way back. */
const PLACES = [
  {
    from: "a channel",
    start: "/#/channels/1",
    open: (page: Page) => page.getByRole("link", { name: "#1", exact: true }).click(),
    around: (page: Page) => page.getByRole("region", { name: "#general" }),
  },
  {
    from: "the Board",
    start: "/#/board",
    open: (page: Page) => page.getByRole("link", { name: new RegExp(TITLE.slice(3)) }).click(),
    around: (page: Page) => page.getByRole("region", { name: "Board" }),
  },
];

for (const { from, start, open, around } of PLACES) {
  test(`from ${from}, a ticket opens on a page of its own, and back returns`, async ({
    page,
    server,
  }, { project }) => {
    test.skip(project.name === "phone", "there the panel fills the screen already");
    fill(server);
    await page.goto(start);
    await open(page);
    await expect(ticket(page)).toBeVisible();
    const before = page.url();

    await out(page).click();
    await expect(page).toHaveURL(new RegExp(`#/tickets/1\\?${AT}&alone=1$`));
    await expect(ticket(page)).toContainText("Merge both.");
    await expect(around(page)).toHaveCount(0);
    await expect(beside(page)).toHaveCount(0);
    await expect(closing(page)).toHaveCount(0);
    await expect(out(page)).toHaveCount(0);
    expect(page.context().pages()).toHaveLength(1);

    await back(page).click();
    await expect(page).toHaveURL(before);
    await expect(around(page)).toBeVisible();
    await expect(closing(page)).toBeVisible();
    // Back went back: the browser's own does not open the page again.
    await page.goBack();
    await expect(page).not.toHaveURL(/alone=1/);
    await page.goForward();
    await expect(page).toHaveURL(before);

    await out(page).click();
    await expect(around(page)).toHaveCount(0);
    await page.goBack();
    await expect(page).toHaveURL(before);
    await expect(around(page)).toBeVisible();
    await expect(closing(page)).toBeVisible();
  });
}

test("the way back keeps the agents' panel, and the way back survives a reload", async ({
  page,
  server,
}, { project }) => {
  test.skip(project.name === "phone", "there the panel fills the screen already");
  fill(server);
  await page.goto("/#/channels/1?agents=ag_1");
  await page.getByRole("link", { name: "#1", exact: true }).click();
  const before = page.url();
  await out(page).click();
  // Not before the page is there: the panel has a ticket of the same name.
  await expect(closing(page)).toHaveCount(0);
  await page.reload();
  await back(page).click();
  await expect(page).toHaveURL(before);
  await closing(page).click();
  await expect(page.locator(".agents-panel")).toBeVisible();
  await expect(page).toHaveURL(/#\/channels\/1\?agents=ag_1$/);
});

for (const key of ["ControlOrMeta", "Shift"] as const) {
  test(`${key} and a click on the way out is the browser's own`, async ({ page, server }, {
    project,
  }) => {
    test.skip(project.name === "phone", "a phone has no such keys");
    fill(server);
    await page.goto("/#/channels/1");
    await page.getByRole("link", { name: "#1", exact: true }).click();
    const before = page.url();
    const [opened] = await Promise.all([
      page.context().waitForEvent("page"),
      out(page).click({ modifiers: [key] }),
    ]);
    await expect(ticket(opened)).toContainText("Merge both.");
    await expect(beside(opened)).toHaveCount(0);
    expect(page.url()).toBe(before);
  });
}

test("its address opens in a new tab, and leads back to the Board with the panel", async ({
  context,
  server,
}) => {
  fill(server);
  const page = await context.newPage();
  await page.goto(ALONE);
  await expect(ticket(page)).toContainText("Merge both.");
  await expect(beside(page)).toHaveCount(0);
  await back(page).click();
  await expect(page).toHaveURL(new RegExp(`#/tickets/1\\?${AT}$`));
  await expect(beside(page)).toBeVisible();
});

test("the address of before still opens the panel, and a phone has no way out of it", async ({
  page,
  server,
}, { project }) => {
  fill(server);
  await page.goto(`/#/tickets/1?${AT}`);
  await expect(beside(page)).toContainText("Merge both.");
  await expect(out(page)).toBeVisible({ visible: project.name !== "phone" });
});

test("the ticket's posts are read once their end is on the screen", async ({ page, server }) => {
  const talk = fill(server);
  await page.goto(ALONE);
  const last = ticket(page).getByText("Post number 40.", { exact: true });
  await expect(last).toBeAttached();
  await expect(last).not.toBeInViewport();
  expect(talk.read_through).toBe(0);
  await last.scrollIntoViewIfNeeded();
  await ticket(page).getByRole("button", { name: "Add a comment" }).scrollIntoViewIfNeeded();
  await expect.poll(() => talk.read_through).toBe(talk.posts.at(-1)?.id);
});

test("on a wide screen the ticket keeps to a column that is good to read", async ({
  page,
  server,
}, { project }) => {
  fill(server);
  await page.goto(ALONE);
  await expect(ticket(page)).toContainText("Merge both.");
  await page.addStyleTag({ content: WIDE_FONT });
  await expectToFit(page, "the ticket alone");
  if (project.name === "phone") return;
  await page.setViewportSize({ width: 1600, height: 900 });
  const main = await ticket(page).locator(".ticket-main").boundingBox();
  const title = await ticket(page).getByRole("heading", { level: 1 }).boundingBox();
  const whole = await ticket(page).boundingBox();
  if (!main || !title || !whole) throw new Error("not on the screen");
  expect(main.width).toBeLessThan(900);
  expect(main.width).toBeGreaterThan(600);
  // In the middle, with its title above it.
  expect(Math.abs(main.x - whole.x - (whole.x + whole.width - main.x - main.width))).toBeLessThan(
    20,
  );
  expect(title.x).toBeGreaterThanOrEqual(main.x);
});
