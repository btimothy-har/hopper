import { expect, expectToFit, type Page, test } from "./stand";
import { FOREMAN, OPERATOR } from "./workspace";

const REPO = "/work/repo";
// The last one, since a ticket opens beside the board on a wide screen.
const heading = (page: Page) => page.getByRole("heading", { level: 1 }).last();
const posts = (page: Page) => page.getByRole("list", { name: "Posts" }).getByRole("listitem");
const at = (path: string, worksite = REPO) => `/#/${path}?worksite=${encodeURIComponent(worksite)}`;
const ticket = (title: string, more = {}) => ({
  worksite: REPO,
  title,
  body: "Why it matters.",
  ...more,
});

test("from nothing to a filed ticket", async ({ page, server }) => {
  await page.goto("/");
  await page.getByRole("button", { name: "Add a worksite" }).click();
  await page.getByLabel(/^Folder/).fill("work/repo");
  await page.getByRole("button", { name: "Add", exact: true }).click();
  await expect(page.getByRole("alert")).toHaveText("a worksite is a full path");
  await page.getByLabel(/^Folder/).fill(REPO);
  await page.getByRole("button", { name: "Add", exact: true }).click();

  await page.getByRole("link", { name: "File a ticket" }).click();
  await page.getByLabel("Title").fill("Show the queue");
  await page.getByLabel("Text").fill("In **order**.");
  await page.getByLabel("Labels").fill("web, board");
  await page.reload();
  await expect(page.getByLabel("Title")).toHaveValue("Show the queue");
  await page.getByRole("button", { name: "File it" }).click();

  await expect(heading(page)).toHaveText("#1 Show the queue");
  await expect(page).toHaveTitle("#1 Show the queue · Hopper");
  // What agents say to each other there is read, and not written, by the person.
  await expect(posts(page).last()).toContainText("You filed this ticket");
  await expect(page.getByRole("textbox")).toHaveCount(0);
  expect(server.workspace.tickets[0]?.labels.map((label) => label.name)).toEqual(["web", "board"]);

  await page.goto(at("file"));
  await expect(page.getByLabel("Title")).toHaveValue("");
});

test("a ticket whose answer got lost is filed once", async ({ page, server }) => {
  server.workspace.addWorksite(REPO);
  await page.goto(at("file"));
  await page.getByLabel("Title").fill("Only one");
  await page.getByLabel("Text").fill("Please.");
  server.loseNextAnswer = true;
  await page.getByRole("button", { name: "File it" }).click();
  await expect(page.getByRole("alert")).toContainText("Try again.");
  await page.getByRole("button", { name: "File it" }).click();
  await expect(heading(page)).toHaveText("#1 Only one");
  expect(server.workspace.tickets).toHaveLength(1);
});

test("a ticket goes through its states, and each step shows in its conversation", async ({
  page,
  server,
}) => {
  server.workspace.addWorksite(REPO);
  server.workspace.file(ticket("Move me"));
  await page.goto(at("tickets/1"));
  const act = async (name: string, fill?: () => Promise<void>) => {
    await page.getByRole("button", { name, exact: true }).click();
    const dialog = page.getByRole("dialog");
    await fill?.();
    await dialog.getByRole("button", { name, exact: true }).click();
    await expect(dialog).toHaveCount(0);
  };
  await act("Make ready");
  await expect(posts(page).last()).toContainText("You made it ready");
  await act("Claim");
  await act("Finish", async () => {
    await page.getByLabel("What to say").fill("It moves.");
    await page.getByLabel("Pull request").fill("https://example.com/pull/1");
  });
  await expect(posts(page).last()).toContainText("You finished it");
  await expect(posts(page).last()).toContainText("It moves.");
  await act("Close", async () => {
    await page.getByLabel("Reason").selectOption("Merged");
  });
  await expect(page.getByLabel("About this ticket")).toContainText("Merged");
  await expect(page.getByRole("button", { name: "Close", exact: true })).toHaveCount(0);
  expect(server.workspace.tickets[0]).toMatchObject({ state: "closed", closed_as: "merged" });
});

test("a refused action says why and keeps the words", async ({ page, server }) => {
  server.workspace.addWorksite(REPO);
  server.workspace.file(ticket("Contested"));
  server.workspace.act(REPO, 1, { action: "promote" });
  await page.goto(at("tickets/1"));
  await page.getByRole("button", { name: "Claim" }).click();
  await page.getByLabel("What to say").fill("Mine now");
  server.workspace.act(REPO, 1, { action: "claim" }, OPERATOR);
  await page.getByRole("dialog").getByRole("button", { name: "Claim" }).click();
  await expect(page.getByRole("alert")).toHaveText("ticket #1 is claimed");
  await expect(page.getByLabel("What to say")).toHaveValue("Mine now");
});

test("an action whose answer got lost is never blindly done again", async ({ page, server }) => {
  server.workspace.addWorksite(REPO);
  server.workspace.file(ticket("Doubtful"));
  await page.goto(at("tickets/1"));
  await page.getByRole("button", { name: "Make ready", exact: true }).click();
  server.loseNextAnswer = true;
  await page.getByRole("dialog").getByRole("button", { name: "Make ready", exact: true }).click();
  await expect(page.getByRole("alert")).toContainText("may have happened or not");
  await page.getByRole("button", { name: "Cancel" }).click();
  await expect(page.getByLabel("About this ticket")).toContainText("number 1 in the queue");
});

test("an edit sends only what was changed", async ({ page, server }) => {
  server.workspace.addWorksite(REPO);
  server.workspace.file(ticket("Before", { labels: ["web"] }));
  await page.goto(at("tickets/1"));
  await page.getByRole("button", { name: "Edit" }).click();
  await page.getByLabel("Title").fill("After");
  const sent = page.waitForRequest((request) => request.method() === "PATCH");
  await page.getByRole("button", { name: "Save" }).click();
  expect((await sent).postDataJSON()).toEqual({ title: "After" });
  await expect(heading(page)).toHaveText("#1 After");
});

const column = (page: Page, name: string) => page.getByRole("region", { name, exact: true });
const cards = (page: Page, name: string) => column(page, name).locator(".card-open");

test("the board shows what others do, filters, and reorders the queue", async ({
  page,
  server,
}) => {
  const { workspace } = server;
  workspace.addWorksite(REPO);
  workspace.addWorksite("/work/other");
  for (const title of ["One", "Two", "Three"]) {
    workspace.file(ticket(title, title === "Two" ? { labels: ["web"] } : {}));
    workspace.act(REPO, workspace.tickets.length, { action: "promote", rank: 9 });
  }
  workspace.file({ ...ticket("Elsewhere"), worksite: "/work/other" });
  await page.goto("/");
  await expect(cards(page, "Ready")).toHaveText(["#1 One", "#2 Two", "#3 Three"]);
  await expect(cards(page, "New")).toHaveText(["#1 Elsewhere"]);
  // Two tickets are number 1, so each card says where it is.
  await expect(column(page, "New").getByRole("listitem")).toContainText("other");

  await page.getByLabel("Worksite").selectOption("repo");
  await expect(cards(page, "New")).toHaveCount(0);
  await expect(column(page, "Ready").locator(".worksite")).toHaveCount(0);
  // With a mouse a card is dragged. The buttons are there for the keyboard, and always on a phone.
  await cards(page, "Ready").last().focus();
  await page.keyboard.press("Tab");
  const up = page.getByRole("button", { name: "Up: #3" });
  await expect(up).toBeFocused();
  await expect(up).toBeInViewport();
  await page.keyboard.press("Enter");
  await expect(cards(page, "Ready")).toHaveText(["#1 One", "#3 Three", "#2 Two"]);

  await expect.poll(() => server.feeds.size).toBe(1);
  workspace.act(REPO, 1, { action: "claim" }, OPERATOR);
  await expect(column(page, "Claimed")).toContainText("kestrel");

  const web = page.getByRole("button", { name: "web", exact: true });
  await web.click();
  await expect(cards(page, "Ready")).toHaveText(["#2 Two"]);
  await page.reload();
  await expect(cards(page, "Ready")).toHaveText(["#2 Two"]);
  await expect(web).toHaveAttribute("aria-pressed", "true");
  await web.click();
  await expect(cards(page, "Ready")).toHaveCount(2);
});

test("a card is dragged to another state, and through the queue", async ({
  page,
  server,
  isMobile,
}) => {
  test.skip(isMobile, "a finger cannot drag a card: a phone has the buttons");
  const { workspace } = server;
  workspace.addWorksite(REPO);
  for (const title of ["One", "Two", "Three"]) workspace.file(ticket(title));
  workspace.act(REPO, 1, { action: "promote" });
  workspace.act(REPO, 2, { action: "promote", rank: 2 });
  await page.goto("/");
  const card = (title: string) => page.getByRole("listitem").filter({ hasText: title });
  const top = { targetPosition: { x: 40, y: 4 } };

  await card("Three").dragTo(card("One"), top);
  await expect(cards(page, "Ready")).toHaveText(["#3 Three", "#1 One", "#2 Two"]);
  await card("Two").dragTo(card("One"), top);
  await expect(cards(page, "Ready")).toHaveText(["#3 Three", "#2 Two", "#1 One"]);
  await card("Three").dragTo(column(page, "Claimed"));
  await expect(cards(page, "Claimed")).toHaveText(["#3 Three"]);

  // Finishing takes words, so it asks for them, and nothing moves until they are there.
  await card("Three").dragTo(column(page, "Done"));
  const dialog = page.getByRole("dialog");
  await dialog.getByLabel("What to say").fill("It works.");
  expect(workspace.tickets[2]?.state).toBe("claimed");
  await dialog.getByRole("button", { name: "Finish" }).click();
  await expect(cards(page, "Done")).toHaveText(["#3 Three"]);
});

test("an agent's work is not taken from it by a drag", async ({ page, server, isMobile }) => {
  test.skip(isMobile, "a finger cannot drag a card: a phone has the buttons");
  const { workspace } = server;
  workspace.addWorksite(REPO);
  workspace.file(ticket("Theirs"));
  workspace.act(REPO, 1, { action: "promote" });
  workspace.act(REPO, 1, { action: "claim" }, OPERATOR);
  await page.goto("/");
  await page.getByRole("listitem").filter({ hasText: "Theirs" }).dragTo(column(page, "Ready"));
  // It is not even asked for: the server would refuse, and the person would be told of a failure.
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await page.getByRole("link", { name: "Settings", exact: true }).click();
  await expect(heading(page)).toHaveText("Settings");
  await expect.poll(() => server.calls).toContain("GET /api/v1/settings");
  expect(server.calls.filter((call) => call.startsWith("POST"))).toEqual([]);
});

test("a ticket with others under it leads to a board of those", async ({ page, server }) => {
  const { workspace } = server;
  workspace.addWorksite(REPO);
  workspace.file(ticket("Whole"));
  workspace.file(ticket("Part", { parent: 1, labels: ["web"] }));
  workspace.file(ticket("Other part", { parent: 1 }));
  workspace.file(ticket("Alone"));
  await page.goto("/");
  await expect(cards(page, "New")).toHaveText(["#1 Whole", "#4 Alone"]);
  await expect(column(page, "New")).toContainText("0 of 2 closed");

  await page.getByRole("link", { name: "Open the tickets under #1" }).click();
  await expect(cards(page, "New")).toHaveText(["#2 Part", "#3 Other part"]);
  await cards(page, "New").first().click();
  await expect(heading(page)).toHaveText("#2 Part");
  await page.getByText("Details").click();
  await expect(page.getByLabel("About this ticket")).toContainText("Parent#1 Whole");
  await page.goBack();
  await page.getByRole("link", { name: "All tickets" }).click();
  await expect(cards(page, "New")).toHaveText(["#1 Whole", "#4 Alone"]);

  // A label finds a ticket wherever it is, and says what it is under.
  await page.getByRole("button", { name: "web", exact: true }).click();
  await expect(cards(page, "New")).toHaveText(["#2 Part"]);
  await expect(column(page, "New")).toContainText("under #1");
});

const dot = (page: Page, title: string, state = "New") =>
  column(page, state).locator(".card", { hasText: title }).locator(".card-dot");

test("a ticket shows a dot for what agents said in it, until the person has read it", async ({
  page,
  server,
}, { project }) => {
  const { workspace } = server;
  workspace.addWorksite(REPO);
  workspace.file(ticket("Talked"));
  workspace.file(ticket("Only mine"));
  workspace.file(ticket("Whole"));
  workspace.file(ticket("Part", { parent: 3 }));
  workspace.file(ticket("Quiet"));
  // A change of state alone, by an agent, lights nothing.
  workspace.act(REPO, 5, { action: "promote" }, FOREMAN);
  const line = (number: number) =>
    workspace.tickets.find((one) => one.number === number)?.conversation_id ?? 0;
  workspace.post(line(1), "A word from the Operator.", OPERATOR);
  workspace.post(line(2), "Mine.", { kind: "human" });
  workspace.post(line(4), "A word under the whole.", OPERATOR);

  await page.goto("/");
  await expect(dot(page, "Talked")).toHaveCount(1);
  await expect(dot(page, "Only mine")).toHaveCount(0);
  await expect(dot(page, "Quiet", "Ready")).toHaveCount(0);
  await expect(dot(page, "Whole")).toHaveCount(1, { timeout: 5000 });
  // The dot has no number in it, and it is said to a reader of the screen.
  await expect(dot(page, "Talked")).toHaveAttribute("aria-hidden", "true");

  // Another tab shows the same dot, and loses it along with this one.
  const second = await page.context().newPage();
  await second.goto("/");
  await expect(dot(second, "Talked")).toHaveCount(1);

  // Reading the ticket to its end sends the mark, and the board is looked at only once that has gone.
  const marked = (id: number) =>
    page.waitForResponse(
      (response) =>
        response.request().method() === "POST" &&
        response.url().endsWith(`/conversations/${id}/read`),
    );
  const talked = workspace.tickets.find((one) => one.number === 1)?.conversation_id ?? 0;
  const sent = marked(talked);
  await column(page, "New").locator(".card-open", { hasText: "Talked" }).click();
  await expect(heading(page)).toHaveText("#1 Talked");
  await sent;
  // On a phone the ticket takes the screen, so the board is back before its cards are looked at.
  await page.goBack();
  await expect(dot(page, "Talked")).toHaveCount(0);
  await expect(dot(second, "Talked")).toHaveCount(0);
  // A parent keeps its dot while a child has something unread, and loses it once that child is read.
  await expect(dot(page, "Whole")).toHaveCount(1);
  await page.getByRole("link", { name: "Open the tickets under #3" }).click();
  const partSent = marked(line(4));
  await column(page, "New").locator(".card-open", { hasText: "Part" }).click();
  await expect(heading(page)).toHaveText("#4 Part");
  await partSent;
  await page.goBack();
  await page.getByRole("link", { name: "All tickets" }).click();
  await expect(dot(page, "Whole")).toHaveCount(0);
  if (project.name === "phone") await expectToFit(page, "the board, with dots");
  await second.close();
});

test("a parent keeps its dot when a child is closed while agents' talk in it is unread", async ({
  page,
  server,
}) => {
  const { workspace } = server;
  workspace.addWorksite(REPO);
  workspace.file(ticket("Whole"));
  workspace.file(ticket("Part", { parent: 1 }));
  const part = workspace.tickets.find((one) => one.number === 2)?.conversation_id ?? 0;
  workspace.post(part, "A word under the whole.", OPERATOR);
  // The Foreman closes the child, and nobody has read what it said. The closed child is not on the board.
  workspace.act(REPO, 2, { action: "close", reason: "dropped", text: "Dropped for now." }, FOREMAN);

  await page.goto("/");
  await expect(column(page, "New").locator(".card", { hasText: "Whole" })).toHaveCount(1);
  await expect(dot(page, "Whole")).toHaveCount(1);
});

test("the board does not ask for closed tickets while they are not shown", async ({
  page,
  server,
}) => {
  const { workspace } = server;
  workspace.addWorksite(REPO);
  workspace.file(ticket("Whole"));
  workspace.file(ticket("Part", { parent: 1 }));
  workspace.act(REPO, 2, { action: "close", reason: "dropped", text: "Dropped for now." }, FOREMAN);
  const asked: string[] = [];
  page.on("request", (request) => {
    if (new URL(request.url()).pathname === "/api/v1/tickets") asked.push(request.url());
  });

  await page.goto("/");
  await expect(column(page, "New").locator(".card", { hasText: "Whole" })).toHaveCount(1);
  // Closed tickets come with their text, so the Board asks for them only when it shows them.
  expect(asked.length).toBeGreaterThan(0);
  const withClosed = asked.filter((url) =>
    (new URL(url).searchParams.get("state") ?? "").includes("closed"),
  );
  expect(withClosed).toEqual([]);
});

test("a ticket opens beside the board, and the board stays as it was", async ({ page, server }, {
  project,
}) => {
  const { workspace } = server;
  workspace.addWorksite(REPO);
  workspace.file(ticket("One", { labels: ["web"] }));
  await page.goto("/");
  await page.getByRole("button", { name: "web", exact: true }).click();
  await cards(page, "New").click();
  await expect(heading(page)).toHaveText("#1 One");
  if (project.name === "phone") {
    await expect(column(page, "New")).toBeHidden();
    await page.getByRole("link", { name: "Back" }).last().click();
  } else {
    await expect(column(page, "New")).toBeVisible();
    await page.keyboard.press("Escape");
  }
  await expect(heading(page)).toHaveText("Board");
  await expect(page.getByRole("button", { name: "web", exact: true })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
});

test("a ticket says who filed it, when, and what it links to", async ({ page, server }) => {
  const { workspace } = server;
  workspace.addWorksite(REPO);
  workspace.file(ticket("Linked"));
  workspace.act(REPO, 1, { action: "promote" });
  workspace.act(REPO, 1, { action: "claim" });
  workspace.act(REPO, 1, {
    action: "finish",
    text: "Done.",
    pull: "https://example.com/pull/1",
  });
  await page.goto(at("tickets/1"));
  await page.getByText("Details").click();
  const facts = page.getByLabel("About this ticket");
  await expect(facts.locator("dt")).toHaveText(["Filed by", "Filed on", "Links"]);
  await expect(facts.locator("dd").first()).toHaveText("You");
  await expect(facts.getByRole("link", { name: "PR #1", exact: true })).toHaveAttribute(
    "href",
    "https://example.com/pull/1",
  );
  // Who finished it is in the log.
  await expect(posts(page).last()).toContainText("You finished it");
});

test("posts by others count as unread until they were on the screen", async ({ page, server }) => {
  const { workspace } = server;
  workspace.addWorksite(REPO);
  const { conversation_id } = workspace.file(ticket("Talk"));
  await page.goto("/#/channels");
  const row = page.getByRole("link", { name: /general/ });
  const section = page.getByRole("link", { name: /^Channels/ });
  await expect(row).toBeVisible();
  await expect.poll(() => server.feeds.size).toBe(1);
  // What agents say on a ticket is not news for the person.
  workspace.post(conversation_id, "I start.", OPERATOR);
  workspace.post(1, "Which order?", FOREMAN);
  workspace.post(1, "See #1.", FOREMAN);
  await expect(row).toContainText("2 unread");
  await expect(section).toContainText("2 unread");
  await row.click();
  await expect(posts(page).last()).toContainText("See #1.");
  await expect(page.getByText("New", { exact: true }).first()).toBeAttached();
  await posts(page).last().scrollIntoViewIfNeeded();
  await expect(section).not.toContainText("unread");
});

test("a link to a ticket opens it beside the channel, which stays as it is", async ({
  page,
  server,
}, { project }) => {
  const { workspace } = server;
  workspace.addWorksite(REPO);
  workspace.file(ticket("Talk", { body: "It needs #2." }));
  workspace.file(ticket("Needed"));
  workspace.post(1, "See #1.", FOREMAN);
  await page.goto("/#/channels/1");
  const text = page.getByRole("textbox", { name: "Write in #general" });
  await text.fill("half a thought");
  await page.getByRole("link", { name: "#1", exact: true }).click();
  await expect(heading(page)).toHaveText("#1 Talk");
  await expect(page).toHaveURL(/#\/channels\/1\?ticket=1/);
  await page.getByRole("link", { name: "#2", exact: true }).click();
  await expect(heading(page)).toHaveText("#2 Needed");
  await expect(page).toHaveURL(/#\/channels\/1\?ticket=2/);
  await page.reload();
  await expect(heading(page)).toHaveText("#2 Needed");

  if (project.name === "phone") {
    await page.getByRole("link", { name: "Back" }).last().click();
  } else {
    await expect(text).toBeInViewport();
    // Escape in a text that is being written closes nothing.
    await text.press("Escape");
    await expect(heading(page)).toHaveText("#2 Needed");
    await page.getByRole("link", { name: "Close the ticket" }).click();
  }
  await expect(page).toHaveURL(/#\/channels\/1$/);
  await expect(text).toHaveValue("half a thought");
});

test("a long channel opens at its end and goes back page by page", async ({ page, server }) => {
  const { workspace } = server;
  workspace.addWorksite(REPO);
  for (let n = 1; n <= 120; n += 1) workspace.post(1, `post ${n}`);
  await page.goto("/#/channels/1");
  await expect(page.getByText("post 120", { exact: true })).toBeInViewport();
  await expect(posts(page)).toHaveCount(50);
  const older = page.getByRole("button", { name: "Show older posts" });
  await older.click();
  await expect(posts(page)).toHaveCount(100);
  await older.click();
  await expect(posts(page)).toHaveCount(120);
  await expect(older).toHaveCount(0);
  workspace.post(1, "and one more", OPERATOR);
  await expect(posts(page)).toHaveCount(121);
});

test("ticks show whether a message was sent, and whether the Foreman has seen it", async ({
  page,
  server,
}) => {
  const { workspace } = server;
  workspace.addWorksite(REPO);
  workspace.addAgent(REPO, FOREMAN);
  await page.goto("/#/channels/1");
  await expect.poll(() => server.feeds.size).toBe(1);
  await page.getByRole("textbox", { name: "Write in #general" }).fill("What is left?");
  await page.getByRole("button", { name: "Send" }).click();
  await expect(posts(page).last().getByRole("img", { name: "Sent" })).toBeVisible();
  const post = workspace.conversations[0]?.posts.at(-1)?.id ?? 0;
  workspace.take(1, post, FOREMAN);
  await expect(
    posts(page)
      .last()
      .getByRole("img", { name: /^Seen by Foreman at/ }),
  ).toBeVisible();
  workspace.take(1, post, FOREMAN, "One ticket.");
  await expect(posts(page).last()).toContainText("One ticket.");
});

test("a channel is opened, archived and opened again", async ({ page, server }) => {
  server.workspace.addWorksite(REPO);
  await page.goto("/#/channels");
  await page.getByRole("button", { name: "Open a channel in repo" }).click();
  await page.getByLabel("Name").fill("release");
  await page.getByRole("button", { name: "Open", exact: true }).click();
  await expect(heading(page)).toHaveText("#release");
  const composer = page.getByRole("textbox", { name: "Write in #release" });
  await composer.fill("Half a sentence");
  // Not in the channel's bar: on its row in the list, which a phone shows by itself.
  await expect(page.getByRole("button", { name: /Archive/ })).toHaveCount(0);
  const channel = page.url();
  await page.goto("/#/channels");
  // Every worksite keeps its general channel.
  await page.getByRole("button", { name: "More for #general" }).click();
  await expect(page.getByRole("button", { name: "Archive #general" })).toHaveCount(0);
  await page.getByRole("button", { name: "More for #release" }).click();
  await expect(page.getByText("You can open it again.")).toBeVisible();
  await page.getByRole("button", { name: "Archive #release" }).click();
  await expect(page.getByRole("link", { name: /release/ })).toHaveCount(0);

  await page.goto(channel);
  await expect(page.getByText("takes no posts")).toBeVisible();
  await expect(page.getByRole("textbox")).toHaveCount(0);
  await page.getByRole("button", { name: "Open it again" }).click();
  await expect(composer).toHaveValue("Half a sentence");

  // The row of an archived channel offers it too.
  await page.goto("/#/channels");
  await page.getByRole("button", { name: "More for #release" }).click();
  await page.getByRole("button", { name: "Archive #release" }).click();
  await page.getByLabel("Show archived channels").check();
  await page.getByRole("button", { name: "More for #release" }).click();
  await page.getByRole("button", { name: "Open #release again" }).click();
  await expect(page.getByRole("link", { name: /release/ })).not.toContainText("archived");
});

test("a worksite is a category: general, then its other channels", async ({ page, server }) => {
  const { workspace } = server;
  workspace.addWorksite(REPO);
  workspace.addWorksite("/work/other");
  const line = workspace.addAgent(REPO, OPERATOR);
  workspace.file(ticket("Talk"));
  await page.goto("/#/channels");
  await page.getByRole("button", { name: "Open a channel in repo" }).click();
  await page.getByLabel("Name").fill("alpha");
  await page.getByRole("button", { name: "Open", exact: true }).click();
  await expect(heading(page)).toHaveText("#alpha");
  await page.goto("/#/channels");
  // Tickets are on the board and not here.
  const rows = (worksite: string) =>
    page
      .getByRole("region", { name: worksite, exact: true })
      .getByRole("list", { name: "Channels" })
      .getByRole("link");
  await expect(rows("repo")).toHaveText(["#general", "#alpha"]);

  // Folded, it shows only what is new, and stays that way.
  const category = page.getByRole("button", { name: "repo", exact: true });
  await category.click();
  await expect(rows("repo")).toHaveCount(0);
  await expect.poll(() => server.feeds.size).toBe(1);
  workspace.post(1, "Look here.", FOREMAN);
  await expect(rows("repo")).toHaveText([/^#general/]);
  await page.reload();
  await expect(category).toHaveAttribute("aria-expanded", "false");
  await expect(rows("repo")).toHaveCount(1);
  await expect(rows("other")).toHaveCount(1);
  await category.click();
  await expect(rows("repo")).toHaveCount(2);

  // What Hopper tells an agent in its direct line is nothing to read, and its session shows it.
  workspace.post(line, "Your blueprint goes on.", { kind: "program" });
  await expect(page.getByRole("link", { name: /^Channels/ })).toContainText("1 unread");
  await page.goto(`/#/channels/${line}`);
  await expect(heading(page)).toHaveText("kestrel");
  await expect(page.getByRole("textbox")).toHaveCount(0);
});

test("a ticket's conversation leads to the ticket", async ({ page, server }) => {
  server.workspace.addWorksite(REPO);
  const { conversation_id } = server.workspace.file(ticket("Talk"));
  await page.goto(`/#/channels/${conversation_id}`);
  await expect(heading(page)).toHaveText("#1 Talk");
  await expect(page).toHaveURL(/#\/tickets\/1/);
});

test("a post written while the server is down is there once it is back", async ({
  page,
  server,
}) => {
  server.workspace.addWorksite(REPO);
  await page.goto("/#/channels/1");
  const text = page.getByRole("textbox", { name: "Write in #general" });
  await text.fill("Still here?");
  await server.stop();
  await page.getByRole("button", { name: "Send" }).click();
  await expect(page.getByRole("alert").first()).toContainText("did not answer");
  await expect(text).toHaveValue("Still here?");
  await server.start();
  await expect(page.getByText("Connection lost")).toHaveCount(0);
  await page.getByRole("button", { name: "Send" }).click();
  await expect(posts(page).last()).toContainText("Still here?");
  expect(server.workspace.conversations[0]?.posts).toHaveLength(1);
});

test("a ticket that is not there says so", async ({ page, server }) => {
  server.workspace.addWorksite(REPO);
  await page.goto(at("tickets/9"));
  await expect(page.getByRole("alert")).toContainText("there is no ticket #9");
});

test("no view is wider than its screen, and no button too narrow for its words", async ({
  page,
  server,
}) => {
  const { workspace } = server;
  workspace.addWorksite(REPO, "a-worksite-with-quite-a-long-name-to-show");
  workspace.file(ticket(`A${"very".repeat(20)}long title`, { labels: ["one", "two", "three"] }));
  for (const path of [
    "/#/board",
    "/#/channels",
    "/#/channels/1",
    at("channels/1", REPO).replace("?", "?ticket=1&"),
    at("tickets/1"),
    at("file"),
  ]) {
    await page.goto(path);
    await expect(page.getByRole("heading").first()).toBeAttached();
    await expect(page.getByText("Loading…")).toHaveCount(0);
    await expectToFit(page, path);
  }
});

test("a label does not look like a state", async ({ page, server }) => {
  // The stand-in gives every label the colour that Ready has.
  server.workspace.addWorksite(REPO);
  server.workspace.file(ticket("Labelled", { labels: ["web"] }));
  Object.assign(server.workspace.tickets[0] ?? {}, { state: "ready", rank: 1 });
  await page.goto(at("tickets/1"));
  const fill = (text: string) =>
    page
      .getByRole("main")
      .getByText(text, { exact: true })
      .first()
      .evaluate((chip) => getComputedStyle(chip).backgroundColor);
  expect(await fill("Ready")).not.toBe(await fill("web"));
});
