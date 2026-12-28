import { expect, type Hopper, type Page, test } from "./hopper";

const REPO = "/work/repo";
const heading = (page: Page) => page.getByRole("heading", { level: 1 }).last();
const posts = (page: Page) => page.getByRole("list", { name: "Posts" }).getByRole("listitem");
const composer = (page: Page) => page.getByRole("textbox", { name: /^Write in/ });
const send = (page: Page) => page.getByRole("button", { name: "Send" });
const ticketAt = (number: number) => `/#/tickets/${number}?worksite=${encodeURIComponent(REPO)}`;

async function signIn(page: Page, hopper: Hopper) {
  await page.goto(await hopper.run("link"));
  await expect(heading(page)).toHaveText("Board");
}

async function addWorksite(page: Page) {
  await page.getByRole("button", { name: "Add a worksite" }).click();
  await page.getByLabel(/^Folder/).fill(REPO);
  await page.getByRole("button", { name: "Add", exact: true }).click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
}

async function file(page: Page, title: string, labels = "") {
  await page.goto("/#/file");
  await page.getByLabel("Title").fill(title);
  await page.getByLabel(/^Text/).fill("Because **it matters**.");
  await page.getByLabel(/^Labels/).fill(labels);
  await page.getByRole("button", { name: "File it" }).click();
  await expect(heading(page)).toContainText(title);
}

async function act(page: Page, name: string, words = "") {
  // A browser draws a tab behind another one about once a second, and each click waits for it to be drawn.
  await page.bringToFront();
  await page.getByRole("button", { name, exact: true }).click();
  const dialog = page.getByRole("dialog");
  if (words) await dialog.getByLabel(/^What to say/).fill(words);
  await dialog.getByRole("button", { name, exact: true }).click();
  await expect(dialog).toHaveCount(0);
}

test("a ticket and what is written in a channel outlive a server that is killed in the middle of a write", async ({
  page,
  hopper,
}) => {
  await signIn(page, hopper);
  await addWorksite(page);
  await file(page, "Survive");
  await page.goto("/#/channels/1");

  const texts = [0, 1, 3, 8, 20].map((wait) => ({ wait, text: `killed after ${wait} ms` }));
  for (const { wait, text } of texts) {
    await composer(page).fill(text);
    await send(page).click();
    await page.waitForTimeout(wait);
    await hopper.stop("SIGKILL");
    await hopper.start();
    await expect(page.getByText("Connection lost")).toHaveCount(0, { timeout: 15_000 });
    // Once the sending has ended, the post is stored or the draft is still here to be sent again. Never neither.
    await expect(composer(page)).toBeEditable();
    if ((await composer(page).inputValue()) !== "") await send(page).click();
    await expect(composer(page)).toHaveValue("");
    await expect(posts(page).filter({ hasText: text })).toHaveCount(1);
  }

  await page.reload();
  await expect(posts(page)).toHaveCount(texts.length);
  for (const { text } of texts) {
    await expect(posts(page).filter({ hasText: text })).toHaveCount(1);
  }
  await page.goto(ticketAt(1));
  await expect(heading(page)).toHaveText("#1 Survive");
  await expect(posts(page)).toHaveCount(1);
});

test("yesterday's backup brings back yesterday", async ({ page, hopper }) => {
  await signIn(page, hopper);
  await addWorksite(page);
  await file(page, "From yesterday");
  // The start above backed up an empty store. The next one, on another day, backs up this ticket.
  await hopper.stop();
  await hopper.letADayPass();
  await hopper.start();
  await hopper.stop();
  await hopper.letADayPass();
  await hopper.start();
  await expect(page.getByText("Connection lost")).toHaveCount(0, { timeout: 15_000 });
  await file(page, "From today");

  await hopper.stop();
  const [yesterday = ""] = (await hopper.run("restore")).split("\n").slice(-2);
  await hopper.run("restore", yesterday);
  await hopper.start();
  await expect(heading(page)).toHaveText("Sign in to Hopper", { timeout: 15_000 });
  await signIn(page, hopper);
  await expect(page.getByRole("link", { name: "#1 From yesterday" })).toBeVisible();
  await expect(page.getByRole("link", { name: "#2 From today" })).toHaveCount(0);
});

test("a ticket's whole life, seen in two tabs", async ({ page, context, hopper }) => {
  await signIn(page, hopper);
  await addWorksite(page);
  await file(page, "First", "web, board");
  await file(page, "Second");
  const board = await context.newPage();
  await board.goto(`/#/board?worksite=${encodeURIComponent(REPO)}`);
  const cards = (state: string) =>
    board.getByRole("region", { name: state, exact: true }).locator(".card-open");
  // The buttons on a card are for a phone and for the keyboard. With a mouse it is dragged.
  const press = (name: string, number: number) =>
    board.getByRole("button", { name: `${name}: #${number}` }).press("Enter");
  await expect(cards("New")).toHaveText(["#1 First", "#2 Second"]);

  await act(page, "Make ready");
  await expect(cards("Ready")).toHaveText(["#2 Second"]);
  await board.bringToFront();
  await press("Make ready", 1);
  await expect(cards("Ready")).toHaveText(["#1 First", "#2 Second"]);
  await press("Down", 1);
  await expect(cards("Ready")).toHaveText(["#2 Second", "#1 First"]);

  await act(page, "Claim");
  await expect(cards("Claimed")).toHaveText(["#2 Second"]);
  await act(page, "Report blocked", "Waiting for #1.");
  await expect(cards("Blocked")).toHaveText(["#2 Second"]);
  await act(page, "Pick up again");
  await act(page, "Release", "Not now.");
  await act(page, "Claim");
  await act(page, "Finish", "It works.");
  await expect(cards("Done")).toHaveText(["#2 Second"]);
  await act(page, "Send back");
  await act(page, "Close");
  await expect(cards("Ready")).toHaveText(["#1 First"]);
  await expect(posts(page).last()).toContainText("You closed it");
  await board.bringToFront();
  await board.getByLabel("Closed").check();
  await expect(cards("Closed")).toHaveText(["#2 Second"]);

  await board.getByRole("button", { name: "web", exact: true }).click();
  await expect(cards("Closed")).toHaveCount(0);
  await expect(cards("Ready")).toHaveText(["#1 First"]);

  await page.bringToFront();
  await page.goto(ticketAt(1));
  await page.getByRole("button", { name: "Edit" }).click();
  await page.getByLabel("Title").fill("First, renamed");
  await page.getByLabel(/^Waits for/).fill("2");
  await page.getByRole("button", { name: "Save" }).click();
  await expect(heading(page)).toHaveText("#1 First, renamed");
  await expect(cards("Ready")).toHaveText(["#1 First, renamed"]);
});

test("channels are opened, written in and archived, and refusals are shown", async ({
  page,
  hopper,
}) => {
  await signIn(page, hopper);
  await addWorksite(page);
  await page.goto("/#/channels");
  await page.getByRole("button", { name: "Open a channel in repo" }).click();
  await page.getByLabel("Name").fill("not a name!");
  await page.getByRole("button", { name: "Open", exact: true }).click();
  await expect(page.getByRole("dialog").getByRole("alert")).not.toBeEmpty();
  await page.getByLabel("Name").fill("release");
  await page.getByRole("button", { name: "Open", exact: true }).click();
  await expect(heading(page)).toHaveText("#release");
  await composer(page).fill("| a | b |\n| --- | ---: |\n| 1 | 2 |");
  await send(page).click();
  await expect(page.getByRole("cell", { name: "2" })).toHaveCSS("text-align", "right");
  // Archive is on the channel's row, which a phone shows in the list alone.
  const channel = page.url();
  await page.goto("/#/channels");
  await page.getByRole("button", { name: "More for #release" }).click();
  await page.getByRole("button", { name: "Archive #release" }).click();
  await expect(page.getByRole("link", { name: /release/ })).toHaveCount(0);
  await page.goto(channel);
  await expect(page.getByText("takes no posts")).toBeVisible();
  await page.getByRole("button", { name: "Open it again" }).click();
  await expect(composer(page)).toBeVisible();
});

test("a code from a terminal is typed on the page and signs that browser in", async ({
  page,
  hopper,
}) => {
  await page.goto("/");
  await expect(heading(page)).toHaveText("Sign in to Hopper");
  await page.getByLabel("Code").pressSequentially(await hopper.run("code"));
  await page.getByRole("button", { name: "Sign in" }).click();
  await expect(heading(page)).toHaveText("Board");
  await page.reload();
  await expect(heading(page)).toHaveText("Board");
});

test("signing out ends the sign-in in every tab", async ({ page, context, hopper }) => {
  await signIn(page, hopper);
  const other = await context.newPage();
  await other.goto("/");
  await expect(heading(other)).toHaveText("Board");
  await page.goto("/#/channels");
  await page.getByRole("button", { name: "Sign out" }).click();
  for (const tab of [page, other]) {
    await expect(heading(tab)).toHaveText("Sign in to Hopper");
  }
});

test("a link works once and not when it is too old, and its token stays nowhere", async ({
  page,
  context,
  hopper,
}) => {
  const asked: string[] = [];
  page.on("request", (request) => asked.push(request.url().replace(/#.*/, "")));
  /** Opens the link, and answers once the page shows this heading. */
  const open = async (link: string, shows: string) => {
    const token = new URL(link).hash.replace("#t=", "");
    expect(token).toMatch(/^[0-9a-f]{64}$/);
    await page.goto(link);
    await expect(heading(page)).toHaveText(shows);
    await expect(page).toHaveURL(new URL("/", link).href);
    const devtools = await context.newCDPSession(page);
    const { entries } = await devtools.send("Page.getNavigationHistory");
    expect(entries.map(({ url }) => url).join()).not.toContain(token);
    expect(asked).toContain(new URL("/sign-in", link).href);
    expect(asked.join()).not.toContain(token);
    expect(await hopper.log()).not.toContain(token);
  };
  const refused = page.getByRole("alert").filter({ hasText: "used already or is too old" });

  const link = await hopper.run("link");
  await open(link, "Board");
  await context.clearCookies();
  await open(link, "Sign in to Hopper");
  await expect(refused).toBeVisible();

  const old = await hopper.run("link");
  await hopper.letLinksExpire();
  await open(old, "Sign in to Hopper");
  await expect(refused).toBeVisible();
});
