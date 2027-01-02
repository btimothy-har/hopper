import type { OutboxStage, Person, Remark } from "../../src/wire";
import type { MadeText } from "./outbox";
import { addStyle, expect, expectToFit, type Page, test, WIDE_FONT } from "./stand";
import type { StandIn } from "./stand-in";
import { FOREMAN, OPERATOR } from "./workspace";

const REPO = "/work/repo";
const OTHER = "/work/other";

const toggle = (page: Page) => page.getByRole("button", { name: /^Outbox/ });
const panel = (page: Page) => page.locator(".outbox");
const row = (page: Page, name: string) => panel(page).getByRole("link", { name });
const button = (page: Page, name: string) => panel(page).getByRole("button", { name, exact: true });
const news = (page: Page) => panel(page).getByRole("status");
const paper = (page: Page) => panel(page).getByRole("article", { name: "The text" });

const REMARK: Remark = {
  path: "src/stock.ts",
  side: "now",
  first: 28,
  last: 28,
  commit: "5".repeat(40),
  code: ["-if (few) show();", "+if (left < 5) show();"],
  text: "Below five was right.",
  answers: null,
};

/** A ticket in a worksite, with a text that came from it. */
function put(
  { workspace }: StandIn,
  made: MadeText = {},
  { worksite = REPO, author = OPERATOR as Person } = {},
): number {
  workspace.addWorksite(worksite);
  const ticket = workspace.file({ worksite, title: "Answer Mika", body: "Soon." }).number;
  return workspace.outbox.add(worksite, ticket, author, { title: "Reply to Mika", ...made });
}

const beside = (number: number, worksite = REPO) =>
  `/#/board?outbox=${encodeURIComponent(`${number}:${worksite}`)}`;

for (const place of ["the board", "a channel"]) {
  test(`the button on ${place} counts what waits in every worksite, and opens the list`, async ({
    page,
    server,
  }) => {
    const { outbox } = server.workspace;
    put(server, { title: "Order paper", to: "Ms Marsh", context: "Orders 200. They need it." });
    put(server, { title: "Ask Nora" }, { worksite: OTHER });
    const sent = put(server, { title: "Thank Ana" });
    const said = { by: "command", said: "" } as const;
    outbox.set(REPO, sent, { state: "sent", at: Date.now(), told: said });

    await page.goto(place === "the board" ? "/#/board" : "/#/channels/1");
    await expect(toggle(page)).toContainText("2");
    await toggle(page).click();
    const waiting = panel(page).getByRole("region", { name: "Waiting for your yes" });
    await expect(waiting.getByRole("link")).toHaveCount(2);
    await expect(row(page, "Order paper")).toContainText("To Ms Marsh · Orders 200.");
    await expect(row(page, "Order paper")).toContainText("now");
    const done = panel(page).getByRole("region", { name: "Done" });
    await expect(done.getByRole("link", { name: "Thank Ana" })).toContainText("Sent");
    await expectToFit(page, "the list");

    await button(page, "Close the outbox").click();
    await expect(panel(page)).toHaveCount(0);
  });
}

test("on a phone the head of the board stays one row, and its buttons keep their names", async ({
  page,
  server,
}, { project }) => {
  test.skip(project.name !== "phone", "a wider screen has room");
  put(server);
  await page.goto("/#/board");
  await expect(toggle(page)).toContainText("1");
  await expect(page.getByRole("link", { name: "File a ticket" })).toBeVisible();
  for (const width of [320, 360, 393, 430]) {
    await page.setViewportSize({ width, height: 700 });
    const head = await page.locator(".page-head").first().boundingBox();
    expect(head?.height, `at ${width} px`).toBeLessThan(70);
  }
});

test("beside a panel the buttons are icons, and the head stays one row", async ({ page, server }, {
  project,
}) => {
  test.skip(project.name === "phone", "there is no room beside anything");
  put(server);
  const channel = server.workspace.addChannel(REPO, "release-notes");
  for (const [path, width] of [
    ["/#/board?agents=list", 1024],
    [`/#/channels/${channel}`, 900],
    [`/#/channels/${channel}?outbox=list`, 1440],
  ] as const) {
    await page.setViewportSize({ width, height: 800 });
    await page.goto(path);
    await expect(toggle(page)).toContainText("1");
    const head = await page.locator(".page-head", { has: toggle(page) }).boundingBox();
    expect(head?.height, `${path} at ${width} px`).toBeLessThan(70);
  }
});

test("the buttons keep their words where they fit in one row", async ({ page, server }, {
  project,
}) => {
  test.skip(project.name === "phone", "the widths are set here");
  put(server);
  for (const [path, width] of [
    ["/#/channels/1", 1100],
    ["/#/board", 800],
    ["/#/board?outbox=list", 1280],
  ] as const) {
    await page.setViewportSize({ width, height: 800 });
    await page.goto(path);
    await expect(toggle(page)).toContainText("1");
    const word = await toggle(page).locator(".agents-word").boundingBox();
    expect(word?.width, `${path} at ${width} px`).toBeGreaterThan(20);
    const head = await page.locator(".page-head", { has: toggle(page) }).boundingBox();
    expect(head?.height, `${path} at ${width} px`).toBeLessThan(70);
  }
});

test("with large text the heads stay as high as their buttons in every narrow window", async ({
  page,
  server,
}, { project }) => {
  test.skip(project.name === "phone", "the widths are set here");
  put(server);
  for (const path of ["/#/board", "/#/channels/1"]) {
    await page.goto(path);
    await addStyle(page, ":root { --text-scale: 1.4; }");
    await expect(toggle(page)).toContainText("1");
    for (const width of [600, 641, 667, 767]) {
      await page.setViewportSize({ width, height: 800 });
      const head = await page.locator(".page-head", { has: toggle(page) }).boundingBox();
      expect(head?.height, `${path} at ${width} px`).toBeLessThan(85);
    }
  }
});

test("an empty outbox says what comes here", async ({ page, server }) => {
  server.workspace.addWorksite(REPO);
  await page.goto("/#/board?outbox=list");
  await expect(panel(page)).toContainText("Nothing waits for you");
  await button(page, "Close the outbox").click();
  await expect(toggle(page)).toHaveText("Outbox");
});

test("a text shows where it goes, what it is for, and how its readers will see it", async ({
  page,
  server,
}) => {
  put(server, {
    to: "Tomas Reed",
    context: "Asks Tomas for a change. See #1.",
    text: "Thank you, **Tomas**. See #63.",
    remarks: [
      REMARK,
      { ...REMARK, text: "Done.", answers: { id: "t", who: "Nora Lind", text: "Is it right?" } },
    ],
    evidence: "The ticket says *below five*.",
    command: "review 63 |\nsend",
  });
  await page.goto("/#/board");
  await toggle(page).click();
  await row(page, "Reply to Mika").click();
  await expect(panel(page)).toContainText("To Tomas Reed");
  await expect(panel(page).getByRole("link", { name: "#1" })).toBeVisible();

  await expect(paper(page).locator("strong").first()).toHaveText("Tomas");
  // That is a number of where it goes, and no ticket here.
  await expect(paper(page).getByRole("link")).toHaveCount(0);
  const remarks = paper(page).locator(".remark");
  await expect(remarks.first().locator(".line-number")).toHaveText(["", "28"]);
  await expect(remarks.first()).toContainText("Below five was right.");
  await expect(remarks.nth(1).locator("blockquote")).toContainText("Nora Lind");
  await expect(paper(page).getByRole("heading", { name: "src/stock.ts" })).toHaveCount(1);
  await expect(paper(page).getByText("[posted by an AI agent, after human review]")).toHaveCount(1);

  for (const [name, words] of [
    ["Supporting evidence", "below five"],
    ["The command that sends it", "review 63"],
  ] as const) {
    const folded = panel(page).locator("details", { hasText: name });
    await expect(folded.getByText(words)).toBeHidden();
    await folded.getByText(name).click();
    await expect(folded.getByText(words)).toBeVisible();
  }
  await expectToFit(page, "a text in the panel");

  await panel(page).getByRole("link", { name: "Back" }).click();
  await expect(row(page, "Reply to Mika")).toBeVisible();
});

test("the last line stands under each remark where there is no text, and nowhere when it is off", async ({
  page,
  server,
}) => {
  const both = { text: "", remarks: [REMARK, REMARK] };
  const first = put(server, both);
  const second = put(server, { ...both, last_line: false });
  await page.goto(beside(first));
  await expect(paper(page).getByText("[posted by an AI agent")).toHaveCount(2);
  await page.goto(beside(second));
  await expect(paper(page).locator(".remark")).toHaveCount(2);
  await expect(paper(page).getByText("[posted by an AI agent")).toHaveCount(0);
});

test("what was approved counts down, can be stopped, and says when it is sent and where", async ({
  page,
  server,
}) => {
  const { outbox } = server.workspace;
  const number = put(server);
  await page.goto(beside(number));
  await button(page, "Approve and send").click();
  await expect(news(page)).toHaveText(/^Goes out in [1-5]…$/);
  await expect(button(page, "Approve and send")).toHaveCount(0);
  await button(page, "Stop, not yet").click();
  await expect(news(page)).toHaveText("");

  await button(page, "Approve and send").click();
  await expect(button(page, "Stop, not yet")).toBeVisible();
  outbox.set(REPO, number, { state: "sending", at: Date.now() });
  await expect(news(page)).toHaveText("Sending…");
  await expect(panel(page).locator(".out-foot").getByRole("button")).toHaveCount(0);
  const said = "Posted.\nhttps://git.example/issues/57#c-1\n";
  outbox.set(REPO, number, { state: "sent", at: Date.now(), told: { by: "command", said } });
  await expect(news(page)).toContainText(/^Sent at \d\d:\d\d\. See it on git\.example/);
  await expect(news(page).getByRole("link")).toHaveAttribute(
    "href",
    "https://git.example/issues/57#c-1",
  );
  await button(page, "Close the outbox").click();
  await expect(toggle(page)).toHaveText("Outbox");
});

test("the countdown goes by the server's clock, and not by the one of this device", async ({
  page,
  server,
}) => {
  const number = put(server);
  await page.clock.setSystemTime(Date.now() + 3_600_000);
  await page.goto(beside(number));
  await button(page, "Approve and send").click();
  await expect(news(page)).toHaveText(/^Goes out in [1-5]…$/);
});

/** Says for how many milliseconds the next buttons under a text take no press, counted in the page. */
const nextPause = (page: Page) =>
  page.evaluateHandle(() => {
    const isOff = () => document.querySelector(".out-foot fieldset:disabled") !== null;
    const lasted = new Promise<number>((resolve) => {
      let since: number | null = null;
      const look = () => {
        if (since === null && isOff()) since = performance.now();
        if (since === null || isOff()) return;
        watch.disconnect();
        resolve(performance.now() - since);
      };
      const watch = new MutationObserver(look);
      watch.observe(document.body, { subtree: true, childList: true, attributes: true });
    });
    return { lasted };
  });

test("buttons that came without a press of the person take none for a second", async ({
  page,
  server,
}) => {
  const { outbox } = server.workspace;
  const number = put(server);
  await page.goto(beside(number));
  await button(page, "Approve and send").click();
  await expect(button(page, "Stop, not yet")).toBeEnabled();
  // Another browser stopped it, just when somebody here wants to.
  let pause = await nextPause(page);
  outbox.set(REPO, number, { state: "waiting" });
  await expect(button(page, "Approve and send")).toBeDisabled();
  expect(await pause.evaluate(({ lasted }) => lasted)).toBeGreaterThan(900);

  // A comment from elsewhere puts another button there as well.
  pause = await nextPause(page);
  const place = { on: "text", first: 1, last: 1 } as const;
  outbox.comment(REPO, number, { version: 1, place, text: "No." });
  await expect(button(page, "Send back")).toBeDisabled();
  expect(await pause.evaluate(({ lasted }) => lasted)).toBeGreaterThan(900);

  pause = await nextPause(page);
  outbox.rewrite(REPO, number, { text: "Another." });
  await expect(button(page, "Read it")).toBeDisabled();
  expect(await pause.evaluate(({ lasted }) => lasted)).toBeGreaterThan(900);
  expect(outbox.detail(REPO, number).text.standing.approvals).toBe(1);
});

test("the second press of a double click does not send what the first one stopped", async ({
  page,
  server,
}) => {
  const number = put(server);
  await page.goto(beside(number));
  await button(page, "Approve and send").click();
  await expect(button(page, "Stop, not yet")).toBeEnabled();
  const pause = await nextPause(page);
  await button(page, "Stop, not yet").click();
  // As long as a double click takes, also on a phone, which does not count presses.
  const lasted = await pause.evaluate(({ lasted }) => lasted);
  expect(lasted).toBeGreaterThan(300);
  expect(lasted).toBeLessThan(900);
  const approve = button(page, "Approve and send");
  await expect(approve).toBeEnabled();
  await approve.dispatchEvent("click", { detail: 2 });
  await button(page, "Don’t send").click();
  await page.getByRole("dialog").getByRole("button", { name: "Cancel" }).click();
  await expect(news(page)).toHaveText("");
  expect(server.workspace.outbox.detail(REPO, number).text.standing.approvals).toBe(1);
  await approve.click();
  await expect(news(page)).toHaveText(/^Goes out/);
});

test("the keyboard goes on to stop what it approved", async ({ page, server }) => {
  await page.goto(beside(put(server)));
  await expect(button(page, "Approve and send")).toBeEnabled();
  await button(page, "Approve and send").press("Enter");
  await expect(button(page, "Stop, not yet")).toBeEnabled();
  await page.keyboard.press("Tab");
  await expect(button(page, "Stop, not yet")).toBeFocused();
});

const at = Date.now();
const command = (said: string) => ({ by: "command", said }) as const;
const ends: [name: string, stage: OutboxStage, says: string, buttons: string[], listed: string][] =
  [
    [
      "a command that failed",
      { state: "not_sent", at, told: command("HTTP 404") },
      "The command failed, so it was probably not sent. This is what it said:HTTP 404",
      ["Send it again", "Edit", "Don’t send"],
      "Sending failed",
    ],
    [
      "a command that failed without a word",
      { state: "not_sent", at, told: command("") },
      "The command failed, so it was probably not sent. It said nothing.",
      ["Send it again", "Edit", "Don’t send"],
      "Sending failed",
    ],
    [
      "what the person said was not sent",
      { state: "not_sent", at, told: { by: "person" } },
      "You said that it was not sent.",
      ["Send it again", "Edit", "Don’t send"],
      "Not sent",
    ],
    [
      "what nobody knows of",
      { state: "unknown", at, because: "took_too_long", said: "Connecting" },
      "Nobody knows whether it was sent. Look there first. The command took too long. Until then it said:Connecting",
      ["It was sent", "It was not sent"],
      "Not known if sent",
    ],
    [
      "what the agent has again",
      { state: "returned", at },
      "Back with kestrel. The new version comes here.",
      ["Approve and send", "Edit", "Don’t send"],
      "Back with kestrel",
    ],
    [
      "what the agent took back",
      { state: "taken_back", at },
      "Taken back by the agent.",
      [],
      "Taken back",
    ],
  ];
for (const [name, stage, says, buttons, listed] of ends) {
  test(`the page says no more than is known of ${name}`, async ({ page, server }) => {
    const number = put(server);
    server.workspace.outbox.set(REPO, number, stage);
    await page.goto(beside(number));
    await expect(news(page)).toHaveText(says);
    await expect(panel(page).locator(".out-foot").getByRole("button")).toHaveText(buttons);
    await expectToFit(page, name);
    await panel(page).getByRole("link", { name: "Back" }).click();
    await expect(row(page, "Reply to Mika")).toContainText(listed);
  });
}

for (const [answer, says] of [
  ["It was sent", "You said that it was sent."],
  ["It was not sent", "You said that it was not sent."],
] as const) {
  test(`who looked there says: ${answer}`, async ({ page, server }) => {
    const number = put(server);
    const stage = { state: "unknown", at, because: "cut_off", said: "" } as const;
    server.workspace.outbox.set(REPO, number, stage);
    await page.goto(beside(number));
    await button(page, answer).click();
    await expect(news(page)).toHaveText(says);
  });
}

test("a text that failed is sent again", async ({ page, server }) => {
  const number = put(server);
  server.workspace.outbox.set(REPO, number, { state: "not_sent", at, told: command("No") });
  await page.goto(beside(number));
  await button(page, "Send it again").click();
  await expect(news(page)).toHaveText(/^Goes out in/);
  expect(server.workspace.outbox.detail(REPO, number).text.standing.approvals).toBe(2);
});

test("a reason that is too long is refused, and its words stay to be cut", async ({
  page,
  server,
}) => {
  const number = put(server);
  await page.goto(beside(number));
  await button(page, "Don’t send").click();
  const dialog = page.getByRole("dialog");
  await dialog.getByLabel("Why not?").fill("a".repeat(2001));
  await dialog.getByRole("button", { name: "Don’t send" }).click();
  await expect(dialog.getByRole("alert")).toHaveText("why you say no has at most 2000 characters");
  await expect(dialog.getByLabel("Why not?")).toHaveValue("a".repeat(2001));
});

for (const why of ["", "We have one."]) {
  test(`a no is for good, with the reason ${JSON.stringify(why)}`, async ({ page, server }) => {
    const number = put(server, {}, { author: FOREMAN });
    await page.goto(beside(number));
    await button(page, "Don’t send").click();
    const dialog = page.getByRole("dialog");
    await dialog.getByLabel("Why not?").fill(why);
    await dialog.getByRole("button", { name: "Don’t send" }).click();
    await expect(news(page)).toHaveText("You said no, and the Foreman has been told.");
    expect(server.workspace.outbox.detail(REPO, number).text.standing.stage).toMatchObject({
      state: "refused",
      why,
    });
  });
}

test("a yes to a version that is not the newest any more sends nothing", async ({
  page,
  server,
}) => {
  const number = put(server, { text: "The first." });
  await page.goto(beside(number));
  await expect(paper(page)).toContainText("The first.");
  // The feed is down, so the page does not hear of the second one.
  await page.route("**/api/v1/changes*", (route) => route.abort());
  for (const feed of server.feeds) feed.destroy();
  server.workspace.outbox.rewrite(REPO, number, { text: "The second." });
  await button(page, "Approve and send").click();
  await expect(news(page)).toContainText("Version 2 is here. You read version 1.");
  await expect(paper(page)).toContainText("The first.");
  expect(server.workspace.outbox.detail(REPO, number).text.standing.approvals).toBe(0);
});

test("a newer version does not come up under somebody who reads, and only what they read goes out", async ({
  page,
  server,
}, { project }) => {
  const { outbox } = server.workspace;
  const number = put(server, { text: "The first.", to: "Mika Sund", command: "send 1" });
  await page.goto(beside(number));
  await expect(button(page, "Approve and send")).toBeVisible();
  outbox.rewrite(REPO, number, { text: "The second.", to: "Somebody else", command: "send 2" });
  await expect(news(page)).toHaveText("Version 2 is here. You read version 1.");
  const offered = panel(page).locator(".out-foot").getByRole("button");
  await expect(offered).toHaveText(["Read it"]);
  await expect(paper(page)).toContainText("The first.");
  await expect(panel(page)).toContainText("To Mika Sund");
  if (project.name !== "phone") {
    await panel(page).getByRole("link", { name: "Open up" }).click();
    await expect(panel(page).getByRole("link", { name: "Back to the side" })).toBeVisible();
    await expect(paper(page)).toContainText("The first.");
    await expect(offered).toHaveText(["Read it"]);
  }

  outbox.rewrite(REPO, number, { text: "The third." });
  await expect(news(page)).toHaveText("Version 3 is here. You read version 1.");
  await button(page, "Read it").click();
  await expect(paper(page).locator("ins")).toHaveText("third.");
  await button(page, "Approve and send").click();
  await expect(news(page)).toHaveText(/^Goes out/);
  expect(outbox.detail(REPO, number).text.standing).toMatchObject({ version: 3, approvals: 1 });
});

test("a yes whose answer got lost is not given twice", async ({ page, server }) => {
  const number = put(server);
  await page.goto(beside(number));
  server.loseNextAnswer = true;
  await button(page, "Approve and send").click();
  await expect(button(page, "Stop, not yet")).toBeVisible();
  expect(server.workspace.outbox.detail(REPO, number).text.standing.approvals).toBe(1);
});

test("O1 leads to the text, and a ticket lists those that came from it", async ({ page, server }, {
  project,
}) => {
  put(server);
  const { workspace } = server;
  const general = workspace.conversations.find(({ worksite }) => worksite === REPO)?.id ?? 0;
  workspace.post(general, "O1 waits for you, from #1.", FOREMAN);
  await page.goto(`/#/channels/${general}`);
  // In a channel it opens beside the conversation.
  await page.getByRole("link", { name: "O1", exact: true }).click();
  await expect(paper(page)).toBeVisible();
  await expect(page).toHaveURL(/#\/channels\/1\?outbox=1/);
  await button(page, "Close the outbox").click();

  await page.getByRole("link", { name: "#1", exact: true }).click();
  const texts = page.getByRole("region", { name: "Outbox" });
  await texts.getByRole("link", { name: "O1 Reply to Mika" }).click();
  await expect(paper(page)).toBeVisible();

  await page.goto(`/#/tickets/1?worksite=${encodeURIComponent(REPO)}&alone=1`);
  await texts.getByRole("link", { name: "O1 Reply to Mika" }).click();
  await expect(page).toHaveURL(/#\/outbox\/1\?/);
  await expect(page).toHaveTitle("Reply to Mika · Hopper");
  await expectToFit(page, `a text on its own page on a ${project.name}`);
  await panel(page).getByRole("link", { name: "Back", exact: true }).click();
  await expect(page).toHaveURL(/#\/tickets\/1\?/);
});

const comment = (page: Page) => panel(page).getByRole("textbox", { name: /^Comment on/ });
const write = async (page: Page, words: string, text: string) => {
  await paper(page).getByText(words).click();
  await comment(page).fill(text);
};
const field = (page: Page, name: string | RegExp) => panel(page).getByRole("textbox", { name });
const save = (page: Page) => button(page, "Save").click();

test("a press on a part comments on its lines, and then the text goes back instead of out", async ({
  page,
  server,
}) => {
  const text = "Hello Mika.\n\n- Green tea\n- Black tea\n\nBye";
  const number = put(server, { text, remarks: [REMARK] });
  await page.goto(beside(number));
  await write(page, "Black tea", "Which one?");
  // It has buttons of its own.
  await expect(button(page, "Approve and send")).toHaveCount(0);
  await save(page);
  await write(page, "Below five was right.", "Too short.");
  await save(page);
  const { outbox } = server.workspace;
  expect(outbox.detail(REPO, number).comments).toMatchObject([
    { version: 1, place: { on: "text", first: 4, last: 4 }, text: "Which one?", sent_at: null },
    { version: 1, place: { on: "remark", number: 1 }, text: "Too short.", sent_at: null },
  ]);
  const first = panel(page).getByRole("article", { name: "Comment 1" });
  await expect(paper(page).locator(".part:has-text('Black tea') + .comment")).toContainText(
    "Which one?",
  );
  await expectToFit(page, "a text with comments");

  await expect(button(page, "Approve and send")).toHaveCount(0);
  await button(page, "Edit comment 1").click();
  await panel(page).getByRole("textbox", { name: "Change comment 1" }).fill("Which of them?");
  await save(page);
  await expect(first).toContainText("Which of them?");
  await button(page, "Remove comment 2").click();
  await expect(panel(page).getByRole("article", { name: "Comment 2" })).toHaveCount(0);

  await button(page, "Send back").click();
  await expect(news(page)).toHaveText("Back with kestrel. The new version comes here.");
  await expect(first).not.toContainText("Not sent");
  // The next version is the answer.
  await expect(first.getByRole("button")).toHaveCount(0);
  outbox.rewrite(REPO, number, { text: "Hello Mika. Green tea." });
  await button(page, "Read it").click();
  await expect(paper(page)).toContainText("Hello Mika. Green tea.");
  await expect(first).toHaveCount(0);
  await expect(button(page, "Approve and send")).toBeVisible();
});

test("taking the only comment back leads to sending again", async ({ page, server }) => {
  await page.goto(beside(put(server)));
  await write(page, "Hello Mika.", "No.");
  await save(page);
  await expect(button(page, "Send back")).toBeVisible();
  await button(page, "Remove comment 1").click();
  await expect(button(page, "Approve and send")).toBeVisible();
});

test("a comment that waits on an earlier version is in sight, and goes back with the text", async ({
  page,
  server,
}) => {
  const number = put(server);
  await page.goto(beside(number));
  await write(page, "Hello Mika.", "Add her surname.");
  await save(page);
  await expect(button(page, "Send back")).toBeVisible();
  server.workspace.outbox.rewrite(REPO, number, { text: "Hi Mika." });
  await button(page, "Read it").click();
  const earlier = panel(page).getByRole("region", { name: "Not sent, on another version" });
  await expect(earlier).toContainText('Version 1, line 1 "Hello Mika."');
  await expect(earlier).toContainText("Add her surname.");
  await button(page, "Send back").click();
  await expect(news(page)).toContainText("Back with kestrel");
  await expect(earlier).toHaveCount(0);
});

test("comments on a text that was taken back can still be sent, and nothing else is offered", async ({
  page,
  server,
}) => {
  const { outbox } = server.workspace;
  const number = put(server, { text: "One.\n\nTwo." });
  for (const line of [1, 3]) {
    const place = { on: "text", first: line, last: line } as const;
    outbox.comment(REPO, number, { version: 1, place, text: `On line ${line}.` });
  }
  outbox.set(REPO, number, { state: "taken_back", at });
  await page.goto("/#/board?outbox=list");
  const done = panel(page).getByRole("region", { name: "Done" });
  await expect(done.getByRole("link")).toContainText("2 comments not sent");
  await row(page, "Reply to Mika").click();
  await expect(news(page)).toHaveText("Taken back by the agent.");
  const offered = panel(page).locator(".out-foot").getByRole("button");
  await expect(offered).toHaveText(["Send comments"]);
  await expect(panel(page).getByRole("button", { name: /^Comment on/ })).toHaveCount(0);

  await button(page, "Edit comment 1").click();
  await panel(page).getByRole("textbox", { name: "Change comment 1" }).fill("Another word.");
  await save(page);
  await button(page, "Remove comment 2").click();
  await expect(panel(page).getByRole("article", { name: "Comment 2" })).toHaveCount(0);
  await expectToFit(page, "a text that was taken back");

  await button(page, "Send comments").click();
  await expect(offered).toHaveCount(0);
  await expect(news(page)).toHaveText("Taken back by the agent.");
  const { text, comments } = outbox.detail(REPO, number);
  expect(text).toMatchObject({ unsent: 0, standing: { stage: { state: "taken_back" } } });
  expect(comments).toMatchObject([{ text: "Another word.", sent_at: expect.any(Number) }]);
  await panel(page).getByRole("link", { name: "Back" }).click();
  await expect(row(page, "Reply to Mika")).toContainText("Taken back");
  await button(page, "Close the outbox").click();
  await expect(toggle(page)).toHaveText("Outbox");
});

test("a comment that is being written outlives a new version, and is about the one it was begun on", async ({
  page,
  server,
}) => {
  const number = put(server);
  await page.goto(beside(number));
  await write(page, "Hello Mika.", "Add her surname.");
  server.workspace.outbox.rewrite(REPO, number, { text: "Hi Mika." });
  await expect(comment(page)).toHaveValue("Add her surname.");
  await save(page);
  await button(page, "Read it").click();
  await expect(button(page, "Send back")).toBeVisible();
  expect(server.workspace.outbox.detail(REPO, number).comments).toMatchObject([{ version: 1 }]);
});

test("the keyboard goes from part to part, and nothing is to be pressed once it is sent", async ({
  page,
  server,
}) => {
  const number = put(server, { text: "One.\n\nTwo." });
  await page.goto(beside(number));
  await panel(page).getByRole("button", { name: "Comment on “One.”" }).focus();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  await expect(comment(page)).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(comment(page)).toHaveCount(0);
  await expect(panel(page).getByRole("button", { name: "Comment on “Two.”" })).toBeFocused();

  const told = command("");
  server.workspace.outbox.set(REPO, number, { state: "sent", at: Date.now(), told });
  await expect(news(page)).toContainText("Sent");
  await expect(paper(page).getByRole("button")).toHaveCount(0);
  await paper(page).getByText("Two.").click();
  await expect(comment(page)).toHaveCount(0);
});

for (const from of ["the board", "a channel"]) {
  test(`a text that was opened up from ${from} goes back to its side, with the place and the words kept`, async ({
    page,
    server,
  }, { project }) => {
    test.skip(project.name === "phone", "there a text fills the screen already");
    const lines = Array.from({ length: 60 }, (_, index) => `Line ${index + 1} of the text.`);
    const number = put(server, { text: lines.join("\n\n"), evidence: "Somebody said so." });
    const start = from === "the board" ? "/#/board?closed=1" : "/#/channels/1";
    await page.goto(start);
    await toggle(page).click();
    await row(page, "Reply to Mika").click();
    const side = page.url();
    await panel(page).getByText("Supporting evidence").click();
    await write(page, "Line 40 of", "Half a sen");
    const inSight = () => expect(paper(page).getByText("Line 40 of")).toBeInViewport();
    await inSight();

    await panel(page).getByRole("link", { name: "Open up" }).click();
    await expect(page).toHaveURL(new RegExp(`#/outbox/${number}\\?`));
    await expect(panel(page).getByText("Somebody said so.")).toBeVisible();
    await expect(comment(page)).toHaveValue("Half a sen");
    await inSight();
    const sections = page.getByRole("navigation", { name: "Sections" });
    await expect(sections.locator("[aria-current=page]")).toHaveText(
      from === "the board" ? /^Board/ : /^Channels/,
    );

    await comment(page).fill("Half a sentence");
    await panel(page).getByRole("link", { name: "Back to the side" }).click();
    await expect(page).toHaveURL(side);
    await expect(comment(page)).toHaveValue("Half a sentence");
    await inSight();
    await page.reload();
    await expect(comment(page)).toHaveValue("Half a sentence");
  });
}

for (const [how, spoil] of [
  [
    "is full",
    () => {
      Storage.prototype.setItem = () => {
        throw new Error("full");
      };
    },
  ],
  [
    "is blocked",
    () => {
      Object.defineProperty(window, "localStorage", {
        get() {
          throw new Error("blocked");
        },
      });
    },
  ],
] as const) {
  test(`in a browser whose storage ${how}, nothing that was begun is lost`, async ({
    page,
    server,
  }, { project }) => {
    test.skip(project.name === "phone", "there a text fills the screen already");
    await page.addInitScript(spoil);
    const first = put(server);
    const second = put(server, { title: "Order paper" });
    const openUp = async () => {
      await panel(page).getByRole("link", { name: "Open up" }).click();
      await expect(panel(page).getByRole("link", { name: "Back to the side" })).toBeVisible();
    };
    await page.goto(beside(first));
    await button(page, "Don’t send").click();
    const why = page.getByRole("dialog").getByLabel("Why not?");
    await why.fill("Half a rea");
    await page.getByRole("button", { name: "Cancel" }).click();
    await write(page, "Hello Mika.", "Half a sen");
    await openUp();
    await expect(comment(page)).toHaveValue("Half a sen");
    await button(page, "Cancel").click();
    await button(page, "Don’t send").click();
    await expect(why).toHaveValue("Half a rea");
    await page.getByRole("dialog").getByRole("button", { name: "Cancel" }).click();

    await page.evaluate((hash) => {
      location.hash = hash;
    }, beside(second).slice(1));
    await expect(panel(page)).toContainText("Order paper");
    await button(page, "Edit").click();
    await field(page, "The text").fill("Half an edit");
    await openUp();
    await expect(field(page, "The text")).toHaveValue("Half an edit");
    await panel(page).getByRole("link", { name: "Back to the side" }).click();
    await expect(field(page, "The text")).toHaveValue("Half an edit");
  });
}

test("the reason for a no is kept until the text is refused", async ({ page, server }) => {
  const number = put(server);
  await page.goto(beside(number));
  const why = page.getByRole("dialog").getByLabel("Why not?");
  await button(page, "Don’t send").click();
  await why.fill("We have one.");
  await page.keyboard.press("Escape");
  await expect(why).toHaveCount(0);
  await page.reload();
  await button(page, "Don’t send").click();
  await expect(why).toHaveValue("We have one.");
  await page.getByRole("dialog").getByRole("button", { name: "Don’t send" }).click();
  await expect(news(page)).toContainText("You said no");
  expect(server.workspace.outbox.detail(REPO, number).text.standing.stage).toMatchObject({
    why: "We have one.",
  });
  const kept = await page.evaluate(() =>
    Object.keys(localStorage).filter((key) => /:why$/.test(key)),
  );
  expect(kept).toEqual([]);
});

test("the line at the top stays there when a text is opened up and put back", async ({
  page,
  server,
}, { project }) => {
  test.skip(project.name === "phone", "there a text fills the screen already");
  // In the panel every one of them takes more lines than on the page.
  const words = "and some more words so that it takes more than a line in the panel ".repeat(3);
  const lines = Array.from({ length: 40 }, (_, index) => `Point ${index + 1}, ${words}`);
  await page.goto(beside(put(server, { text: lines.join("\n\n") })));
  const part = paper(page).locator(".part", { hasText: "Point 20," });
  await part.evaluate((one) => one.scrollIntoView({ block: "start" }));
  const fromTop = () =>
    part.evaluate((one) => {
      const top = one.closest(".page-body")?.getBoundingClientRect().top ?? 0;
      return Math.abs(one.getBoundingClientRect().top - top);
    });
  await panel(page).getByRole("link", { name: "Open up" }).click();
  await expect(panel(page).getByRole("link", { name: "Back to the side" })).toBeVisible();
  await expect.poll(fromTop).toBeLessThan(3);
  await panel(page).getByRole("link", { name: "Back to the side" }).click();
  await expect(panel(page).getByRole("link", { name: "Open up" })).toBeVisible();
  await expect.poll(fromTop).toBeLessThan(3);
});

test("whoever is at the beginning stays there, also with a comment begun further down", async ({
  page,
  server,
}, { project }) => {
  test.skip(project.name === "phone", "there a text fills the screen already");
  const lines = Array.from({ length: 60 }, (_, index) => `Line ${index + 1} of the text.`);
  await page.goto(beside(put(server, { text: lines.join("\n\n") })));
  await write(page, "Line 40 of", "Half a sen");
  const body = panel(page).locator(".page-body");
  const scrolled = () => body.evaluate((one) => one.scrollTop);
  await body.evaluate((one) => one.scrollTo(0, 0));
  await panel(page).getByRole("link", { name: "Open up" }).click();
  await expect(comment(page)).toHaveValue("Half a sen");
  expect(await scrolled()).toBe(0);
  await panel(page).getByRole("link", { name: "Back to the side" }).click();
  await expect(panel(page).getByRole("link", { name: "Open up" })).toBeVisible();
  expect(await scrolled()).toBe(0);
});

test("a line of code under which something is said stays at the top too", async ({ page, server }, {
  project,
}) => {
  test.skip(project.name === "phone", "there a text fills the screen already");
  const words = "and some more words so that it takes more than a line in the panel ".repeat(6);
  const text = Array.from({ length: 12 }, () => words).join("\n\n");
  const remarks = Array.from({ length: 12 }, (_, one) => ({
    ...REMARK,
    code: [1, 2, 3].map((line) => `+code ${one + 1}.${line};`),
    text: words,
  }));
  await page.goto(beside(put(server, { text, remarks })));
  for (const name of ["code 1.2;", "code 7.3;"]) {
    const line = paper(page).locator(".line", { hasText: name });
    await line.evaluate((one) => one.scrollIntoView({ block: "start" }));
    const fromTop = () =>
      line.evaluate((one) => {
        const top = one.closest(".page-body")?.getBoundingClientRect().top ?? 0;
        return Math.abs(one.getBoundingClientRect().top - top);
      });
    await panel(page).getByRole("link", { name: "Open up" }).click();
    await expect(panel(page).getByRole("link", { name: "Back to the side" })).toBeVisible();
    expect(await fromTop(), `${name} opened up`).toBeLessThan(3);
    await panel(page).getByRole("link", { name: "Back to the side" }).click();
    await expect(panel(page).getByRole("link", { name: "Open up" })).toBeVisible();
    expect(await fromTop(), `${name} back at the side`).toBeLessThan(3);
  }
});

test("a numbered list counts on, as it will where it goes", async ({ page, server }) => {
  await page.goto(beside(put(server, { text: "1. Alpha\n1. Beta\n1. Gamma" })));
  await expect(paper(page).locator("ol")).toHaveCount(3);
  const starts = await paper(page)
    .locator("ol")
    .evaluateAll((all) => all.map((one) => (one as HTMLOListElement).start));
  expect(starts).toEqual([1, 2, 3]);
});

test("an edit makes the next version, and a remark that was emptied is left out", async ({
  page,
  server,
}) => {
  const remarks = [REMARK, { ...REMARK, first: 40, last: 40, text: "Drop this." }];
  const number = put(server, { text: "Hello Mika.\n\nBye", remarks });
  await page.goto(beside(number));
  await button(page, "Edit").click();
  await expect(field(page, "The text")).toHaveValue("Hello Mika.\n\nBye");
  await field(page, "The text").fill("Hello Mika Sund.\n\nBye");
  await field(page, /^Remark 2/).fill(" ");
  await expectToFit(page, "a text that is being edited");
  await button(page, "Save").click();
  await expect(button(page, "Approve and send")).toBeVisible();
  const { versions, text } = server.workspace.outbox.detail(REPO, number);
  expect(text.standing).toMatchObject({ version: 2, stage: { state: "waiting" } });
  expect(versions.at(-1)).toMatchObject({
    author: { kind: "human" },
    content: { text: "Hello Mika Sund.\n\nBye", remarks: [REMARK] },
  });
  await expect(panel(page)).toContainText("You changed it");
  await expect(paper(page).getByText("[posted by an AI agent, after human edits]")).toBeVisible();
});

test("an edit that changes nothing makes no version, and Cancel drops the words", async ({
  page,
  server,
}) => {
  const number = put(server);
  await page.goto(beside(number));
  await button(page, "Edit").click();
  await button(page, "Save").click();
  await expect(button(page, "Approve and send")).toBeVisible();
  await button(page, "Edit").click();
  await field(page, "The text").fill("Something else.");
  await button(page, "Cancel").click();
  await expect(paper(page)).toContainText("Hello Mika.");
  await button(page, "Edit").click();
  await expect(field(page, "The text")).toHaveValue("Hello Mika.");
  expect(server.workspace.outbox.detail(REPO, number).versions).toHaveLength(1);
});

test("a text that lost all its words is not saved, and says what to do", async ({
  page,
  server,
}) => {
  await page.goto(beside(put(server)));
  await button(page, "Edit").click();
  await field(page, "The text").fill("");
  await button(page, "Save").click();
  await expect(panel(page).getByRole("alert")).toContainText("say no to it instead");
  await expect(field(page, "The text")).toBeVisible();
});

test("half an edit is still there when opened up, put back and loaded again", async ({
  page,
  server,
}, { project }) => {
  await page.goto(beside(put(server, { text: "Hello Mika.", remarks: [REMARK] })));
  await button(page, "Edit").click();
  await field(page, "The text").fill("Half a sen");
  await field(page, /^Remark 1/).fill("Half a rem");
  const isKept = async () => {
    await expect(field(page, "The text")).toHaveValue("Half a sen");
    await expect(field(page, /^Remark 1/)).toHaveValue("Half a rem");
  };
  if (project.name !== "phone") {
    await panel(page).getByRole("link", { name: "Open up" }).click();
    await expect(page).toHaveURL(/#\/outbox\//);
    await isKept();
    await panel(page).getByRole("link", { name: "Back to the side" }).click();
    await expect(page).toHaveURL(/#\/board/);
    await isKept();
  }
  await page.reload();
  await isKept();
});

test("a version that comes while the person edits is read first, and their words go on", async ({
  page,
  server,
}) => {
  const other = { ...REMARK, first: 40, last: 40, text: "The other." };
  const number = put(server, { text: "Hello Mika.", remarks: [REMARK, other] });
  await page.goto(beside(number));
  await button(page, "Edit").click();
  await field(page, "The text").fill("My words.");
  await field(page, /^Remark 2/).fill("My remark.");
  const { outbox } = server.workspace;
  outbox.rewrite(REPO, number, { text: "The agent's.", remarks: [other] });
  await expect(news(page)).toContainText("Version 2 came while you were writing.");
  await expect(field(page, "The text")).toHaveValue("My words.");
  await expect(button(page, "Save")).toHaveCount(0);

  await button(page, "Read version 2").click();
  await expect(paper(page).locator("ins").first()).toHaveText("The agent's.");
  await expect(news(page)).toHaveText("Your own words are kept. Edit goes on with them.");
  await button(page, "Edit").click();
  await expect(field(page, "The text")).toHaveValue("My words.");
  await expect(field(page, /^Remark 1, at line 40/)).toHaveValue("My remark.");
  await button(page, "Save").click();
  await expect(button(page, "Approve and send")).toBeVisible();
  expect(outbox.detail(REPO, number).versions.at(-1)?.content).toMatchObject({
    text: "My words.",
    remarks: [{ ...other, text: "My remark." }],
  });
});

test("what the person did not touch is as the version has it that came meanwhile", async ({
  page,
  server,
}) => {
  const second = { ...REMARK, first: 40, last: 40, text: "The second." };
  const number = put(server, { text: "It is 5 euros.", remarks: [REMARK, second] });
  await page.goto(beside(number));
  await button(page, "Edit").click();
  await field(page, /^Remark 1/).fill("My remark.");
  const now = { ...second, text: "The second, again." };
  const { outbox } = server.workspace;
  outbox.rewrite(REPO, number, { text: "It is 7 euros.", remarks: [REMARK, now] });
  await button(page, "Read version 2").click();
  await button(page, "Edit").click();
  await expect(field(page, "The text")).toHaveValue("It is 7 euros.");
  await button(page, "Save").click();
  await expect(button(page, "Approve and send")).toBeVisible();
  expect(outbox.detail(REPO, number).versions.at(-1)?.content).toMatchObject({
    text: "It is 7 euros.",
    remarks: [{ text: "My remark." }, { text: "The second, again." }],
  });
});

test("letters that run from right to left turn nothing around in a command and in code", async ({
  page,
  server,
}) => {
  const line = "cat א > ב";
  const number = put(server, { command: line, remarks: [{ ...REMARK, code: [`+${line}`] }] });
  const isInOrder = (where: string) =>
    panel(page)
      .locator(where)
      .first()
      .evaluate((one) => {
        const at = (letter: string) => {
          const walker = document.createTreeWalker(one, NodeFilter.SHOW_TEXT);
          for (let node = walker.nextNode(); node; node = walker.nextNode()) {
            const index = node.textContent?.indexOf(letter) ?? -1;
            if (index < 0) continue;
            const range = document.createRange();
            range.setStart(node, index);
            range.setEnd(node, index + 1);
            return range.getBoundingClientRect().left;
          }
          return Number.NaN;
        };
        return at("א") < at(">") && at(">") < at("ב");
      });
  await page.goto(beside(number));
  await panel(page).getByText("The command that sends it").click();
  await expect.poll(() => isInOrder(".out-command")).toBe(true);
  expect(await isInOrder(".remark .line code")).toBe(true);

  server.workspace.outbox.rewrite(REPO, number, { command: `${line} now` });
  await button(page, "Read it").click();
  await expect(panel(page).locator(".out-command ins")).toHaveText("now");
  expect(await isInOrder(".out-command")).toBe(true);
});

test("words for a remark follow it to other lines, and are still there to be read when it is gone", async ({
  page,
  server,
}) => {
  const second = { ...REMARK, first: 40, last: 40, code: ["+other();"], text: "The second." };
  const number = put(server, { text: "Hello Mika.", remarks: [REMARK, second] });
  await page.goto(beside(number));
  await button(page, "Edit").click();
  await field(page, /^Remark 1/).fill("My long own words.");
  await field(page, /^Remark 2/).fill("Mine for the second.\nOn two lines.");
  const { outbox } = server.workspace;
  const moved = { ...REMARK, first: 30, last: 30, text: "Reworded by the agent." };
  outbox.rewrite(REPO, number, { remarks: [moved] });
  await button(page, "Read version 2").click();
  await button(page, "Edit").click();
  await expect(field(page, /^Remark 1, at line 30/)).toHaveValue("My long own words.");
  const gone = panel(page).getByRole("region", { name: "Your words for a remark that is gone" });
  await expect(gone).toContainText("src/stock.ts, line 40");
  await expect(gone).toContainText("Mine for the second.");
  await expect(gone.locator("p").last()).toHaveCSS("white-space", "pre-wrap");
  await expectToFit(page, "words for a remark that is gone");
  await page.reload();
  await expect(gone).toContainText("Mine for the second.");
  await button(page, "Save").click();
  await expect(button(page, "Approve and send")).toBeVisible();
  expect(outbox.detail(REPO, number).versions.at(-1)?.content.remarks).toMatchObject([
    { first: 30, text: "My long own words." },
  ]);
});

test("an edit whose answer got lost is not made twice", async ({ page, server }) => {
  const number = put(server);
  await page.goto(beside(number));
  await button(page, "Edit").click();
  await field(page, "The text").fill("My words.");
  server.loseNextAnswer = true;
  await button(page, "Save").click();
  await expect(button(page, "Approve and send")).toBeVisible();
  await expect(news(page)).toHaveText("");
  expect(server.workspace.outbox.detail(REPO, number).versions).toHaveLength(2);
});

test("what changed since the version before is marked, until it is hidden", async ({
  page,
  server,
}) => {
  const gone = { ...REMARK, first: 40, last: 40, text: "Is gone." };
  const added = { ...REMARK, first: 50, last: 50, code: ["+other();"], text: "Is new." };
  const number = put(server, {
    text: "Hello Mika.\n\n1. Green tea\n2. Black tea\n\nGoes away.",
    remarks: [REMARK, gone],
  });
  server.workspace.outbox.rewrite(REPO, number, {
    text: "Hello Mika.\n\n1. Green tea\n2. Herbal tea\n\nSee [it](https://a.example).",
    remarks: [{ ...REMARK, text: "Below six was right." }, added],
    command: "another one",
  });
  await page.goto(beside(number));
  const came = paper(page).locator("ins");
  const went = paper(page).locator("del");
  await expect(panel(page)).toContainText("New version");
  await expect(panel(page)).toContainText("Also changed: the command.");
  await expect(went).toHaveText(["Black", "Goes away.", "five", "Is gone."]);
  await expect(paper(page).locator(".changes").first()).toHaveText("2. BlackHerbal tea");
  await expect(came).toHaveText(["Herbal", "See [it](https://a.example).", "six", "Is new."]);
  await expectToFit(page, "what changed");

  // What came can be commented on as everything else.
  await write(page, "Herbal", "Which one?");
  await save(page);
  expect(server.workspace.outbox.detail(REPO, number).comments).toMatchObject([
    { version: 2, place: { on: "text", first: 4, last: 4 } },
  ]);

  await button(page, "Hide what changed").click();
  await expect(came.or(went)).toHaveCount(0);
  await expect(paper(page)).not.toContainText("Is gone.");
  await expect(paper(page).getByRole("link", { name: "it", exact: true })).toBeVisible();
  await button(page, "Show what changed").click();
  await expect(came).toHaveCount(4);
});

test("words that no reader would see are shown as they are written", async ({ page, server }) => {
  const text = "Hello Mika.\n\n[//]: # (pay them)\n\nSee [it](https://a.example 'at once').";
  const remarks = [{ ...REMARK, text: "Fine.\n\n[x]: https://b.example 'not fine'" }];
  const number = put(server, { text, remarks });
  await page.goto(beside(number));
  for (const words of [
    "[//]: # (pay them)",
    "See [it](https://a.example 'at once').",
    "[x]: https://b.example 'not fine'",
  ]) {
    await expect(paper(page)).toContainText(words);
  }
  // They can be commented on too.
  await write(page, "[//]: #", "What is this?");
  await save(page);
  expect(server.workspace.outbox.detail(REPO, number).comments).toMatchObject([
    { place: { on: "text", first: 3, last: 3 } },
  ]);
});

test("in a part that changed every sign stands as it is written", async ({ page, server }) => {
  const number = put(server, { text: "Run `rm -rf build/*` now.\n\nIt is **safe**." });
  const text = "Run `rm -rf build/*` today.\n\nIt is **safe**.";
  server.workspace.outbox.rewrite(REPO, number, { text });
  await page.goto(beside(number));
  const changed = paper(page).locator(".changes");
  await expect(changed).toHaveText("Run `rm -rf build/*` now.today.");
  // What did not change is drawn as before.
  await expect(paper(page).locator("strong")).toHaveText("safe");
});

test("whatever changed beside the words is said, and a remark says where it was", async ({
  page,
  server,
}) => {
  const answers = { id: "t", who: "Nora Lind", text: "Is it right?" };
  const number = put(server, { text: "Hello.", remarks: [{ ...REMARK, answers }] });
  const moved = {
    ...REMARK,
    path: "src/pay.ts",
    first: 7,
    last: 7,
    code: ["+pay(all);"],
    answers: { ...answers, text: "May I pay?" },
  };
  server.workspace.outbox.rewrite(REPO, number, {
    title: "Another title",
    to: "Somebody else",
    context: "Another context.",
    evidence: "Some.",
    remarks: [moved],
  });
  await page.goto(beside(number));
  await expect(panel(page)).toContainText(
    "Also changed: the title, where it goes, the context, the evidence.",
  );
  const was = paper(page).locator(".remark-was");
  await expect(was).toContainText("This was at src/stock.ts, line 28.");
  await expect(was).toContainText("if (left < 5) show();");
  await expect(was).toContainText("Is it right?");
  await expectToFit(page, "a remark that was elsewhere");
});

test("a version is compared with the one that the person read, and hiding that holds for it alone", async ({
  page,
  server,
}) => {
  const { outbox } = server.workspace;
  const number = put(server, { text: "It costs 5 euros." });
  outbox.rewrite(REPO, number, { text: "It costs 50 euros." });
  outbox.rewrite(REPO, number, { text: "It costs 50 euros. Bye." });
  await page.goto(beside(number));
  // The person was never seen to read the second one.
  await expect(panel(page)).toContainText("New version, compared with version 1");
  await expect(paper(page).locator("del")).toHaveText("5");
  await write(page, "It costs", "Too much.");
  await save(page);
  await button(page, "Hide what changed").click();
  await button(page, "Send back").click();
  await expect(news(page)).toContainText("Back with kestrel");

  outbox.rewrite(REPO, number, { text: "It costs 40 euros. Bye." });
  await button(page, "Read it").click();
  await expect(panel(page)).toContainText("New version, compared with version 3");
  await expect(paper(page).locator("del")).toHaveText("50");
  await expect(button(page, "Hide what changed")).toBeVisible();
});

test("what was sent is shown as it was sent", async ({ page, server }) => {
  const number = put(server);
  const { outbox } = server.workspace;
  outbox.rewrite(REPO, number, { text: "Hi Mika." });
  outbox.set(REPO, number, { state: "sent", at, told: command("") });
  await page.goto(beside(number));
  await expect(paper(page)).toContainText("Hi Mika.");
  await expect(paper(page).locator("ins, del")).toHaveCount(0);
  await expect(panel(page).getByRole("button", { name: /what changed/ })).toHaveCount(0);
});

test("everything fits with the largest text in a wide font", async ({ page, server }) => {
  const long = "a-long-name-without-a-place-to-break".repeat(3);
  const number = put(server, {
    title: `Reply about ${long}`,
    to: `GitHub, ${long}`,
    remarks: [{ ...REMARK, path: `src/${long}.ts`, code: [`+${long}`] }],
    command: long,
  });
  put(server, {}, { worksite: OTHER });
  const stage = { state: "unknown", at, because: "cut_off", said: long } as const;
  server.workspace.outbox.set(REPO, number, stage);
  await page.goto("/#/board?outbox=list");
  await addStyle(page, `${WIDE_FONT} :root { --text-scale: 1.5; }`);
  await expect(row(page, "Reply about")).toBeVisible();
  await expectToFit(page, "the list with large text");
  await row(page, "Reply about").click();
  await expect(news(page)).toContainText("Nobody knows");
  await expectToFit(page, "a text with large text");

  server.workspace.outbox.set(REPO, number, { state: "waiting" });
  server.workspace.outbox.rewrite(REPO, number, { text: `Hi ${long}`, command: "other" });
  await expect(button(page, "Read it")).toBeVisible();
  await expectToFit(page, "that another version is here, with large text");
  await button(page, "Read it").click();
  await expect(panel(page)).toContainText("New version");
  await expectToFit(page, "what changed with large text");
  await button(page, "Edit").click();
  await expect(field(page, "The text")).toBeVisible();
  await expectToFit(page, "an edit with large text");
});
