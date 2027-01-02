import { expect, expectToFit, type Page, test } from "./stand";
import { FOREMAN, OPERATOR } from "./workspace";

const REPO = "/work/repo";
const heading = (page: Page) => page.getByRole("heading", { level: 1 }).last();
const about = (page: Page) => page.getByRole("region", { name: "About this agent" });
const entries = (page: Page) =>
  page.getByRole("list", { name: "Session", exact: true }).locator(":scope > li");

test("each worksite shows whether its Foreman is there", async ({ page, server }) => {
  const { workspace } = server;
  workspace.addWorksite(REPO);
  workspace.addWorksite("/work/other");
  workspace.addAgent(REPO, FOREMAN);
  await page.goto("/#/channels");
  const site = (name: string) => page.getByRole("region", { name, exact: true });
  await expect(site("repo")).toContainText("Idle");
  await expect(site("repo").locator(".presence")).toHaveAttribute("title", "Foreman idle");
  await expect(site("other")).toContainText("Offline");
  await expect.poll(() => server.feeds.size).toBe(1);
  workspace.setState("ag_2", { state: "working" });
  await expect(site("repo")).toContainText("Working");
  await expect(site("repo").locator(".presence")).toHaveAttribute("title", "Foreman working");
  await site("repo")
    .getByRole("link", { name: /Foreman/ })
    .click();
  await expect(heading(page)).toHaveText("Foreman");
});

test("a session is read as it happens, with what a call gave folded into it", async ({
  page,
  server,
}) => {
  const { workspace } = server;
  workspace.addWorksite(REPO);
  workspace.addAgent(REPO, OPERATOR);
  const { transcript } = workspace.agent("ag_1");
  const at = Date.now();
  for (let n = 1; n <= 250; n += 1) transcript.push({ kind: "said", at, text: `line ${n}` });
  await page.goto("/#/agents/ag_1");
  await expect(page.getByText("line 250", { exact: true })).toBeInViewport();
  await expect(entries(page)).toHaveCount(200);
  await page.getByRole("button", { name: "Show earlier entries" }).click();
  await expect(entries(page)).toHaveCount(250);

  transcript.push({ kind: "called", at, call: "c1", tool: "shell", arguments: { run: "ls" } });
  await expect(entries(page).last()).toContainText("no answer yet");
  transcript.push({ kind: "returned", at, call: "c1", text: "README.md", failed: false });
  await expect(entries(page).last()).toContainText("done");
  await expect(entries(page)).toHaveCount(251);
  await expect(page.getByText("README.md")).toBeHidden();
  await entries(page).last().getByText("shell").click();
  await expect(page.getByText("README.md")).toBeVisible();
});

test("a message brings a Foreman online, and wakes nobody who is there", async ({
  page,
  server,
}) => {
  const { workspace } = server;
  workspace.addWorksite(REPO);
  await page.goto("/#/channels/1");
  const write = async (text: string) => {
    await page.getByRole("textbox", { name: "Write in #general" }).fill(text);
    await page.getByRole("button", { name: "Send" }).click();
    await expect(page.getByText(text)).toBeVisible();
  };
  const foremen = () => workspace.agents.filter((one) => one.agent.person.kind === "foreman");
  await expect(page.getByText("Offline").first()).toBeAttached();
  await write("Is anybody there?");
  await expect.poll(() => foremen().length).toBe(1);
  await expect(page.getByText("Starting").first()).toBeAttached();
  await expect(page).toHaveURL(/channels\/1$/);

  await expect.poll(() => server.feeds.size).toBe(1);
  workspace.setState("ag_1", { state: "working" });
  await expect(page.getByText("Working").first()).toBeAttached();
  await write("Later is fine.");
  expect(foremen()).toHaveLength(1);
  expect(workspace.agent("ag_1").asked).toEqual([]);

  // The person stopped this one, so only they start it again. What they write waits for it.
  workspace.setState("ag_1", { state: "stopped" });
  await expect(
    page
      .getByRole("link", { name: /stopped/i })
      .filter({ visible: true })
      .last(),
  ).toBeVisible();
  const stopped = page.getByText(
    "You stopped the Foreman. It reads your messages once you restart it.",
  );
  await expect(stopped).toBeVisible();
  await write("For later.");
  await page.waitForTimeout(300);
  expect(workspace.agent("ag_1").asked).toEqual([]);
  await expectToFit(page, "a channel of a stopped Foreman");
  await page.getByRole("button", { name: "Restart" }).click();
  await expect(stopped).toHaveCount(0);
  expect(workspace.agent("ag_1").asked).toEqual(["restart"]);

  // One that ended goes on where it was.
  workspace.setState("ag_1", { state: "ended", why: "It was closed.", again: null });
  await expect(page.getByText("Offline").first()).toBeAttached();
  await write("And now?");
  await expect.poll(() => workspace.agent("ag_1").asked).toEqual(["restart", "restart"]);
  expect(foremen()).toHaveLength(1);
});

test("a Foreman that fell over says that Hopper starts it again, and can be kept down", async ({
  page,
  server,
}) => {
  const { workspace } = server;
  workspace.addWorksite(REPO);
  workspace.addAgent(REPO, FOREMAN);
  const why = "Its program ended by itself with exit code 143";
  const again = { tries: 3, at: new Date(2030, 0, 2, 14, 5).getTime() };
  workspace.setState("ag_2", { state: "ended", why, again });
  await page.goto("/#/agents/ag_2");
  await expect(about(page)).toContainText(
    `${why}. Hopper starts it again by itself, next at 14:05. It has tried 3 times so far.`,
  );
  await expectToFit(page, "the page of a Foreman that fell over");
  await about(page).getByRole("button", { name: "Stop" }).click();
  await expect.poll(() => workspace.agent("ag_2").asked).toEqual(["stop"]);
});

test("a start that waits for the set-up command says so", async ({ page, server }) => {
  const { workspace } = server;
  const line = "Running the worksite's set-up command, for at most 10 minutes.";
  workspace.addWorksite(REPO);
  workspace.addAgent(REPO, OPERATOR);
  workspace.setState("ag_1", { state: "starting", line });
  await page.goto("/#/agents/ag_1");
  await expect(about(page)).toContainText("Starting");
  await expect(about(page)).toContainText(line);
  await expectToFit(page, "the agent's page");

  await expect.poll(() => server.feeds.size).toBe(1);
  workspace.setState("ag_1", { state: "starting", line: null });
  await expect(about(page)).not.toContainText(line);
  await expect(about(page)).toContainText("Starting");
});

test("an agent is stopped, restarted and closed", async ({ page, server }) => {
  const { workspace } = server;
  workspace.addWorksite(REPO);
  workspace.addAgent(REPO, OPERATOR);
  // At rest too, since something that it left in the background may still run.
  workspace.setState("ag_1", { state: "idle" });
  await page.goto("/#/agents/ag_1");
  await expect(about(page)).toContainText("Idle");
  await expect(about(page).getByText("hopper open kestrel", { exact: true })).toBeVisible();

  await page.getByRole("button", { name: "Stop", exact: true }).click();
  await expect(about(page).getByText("Stopped", { exact: true })).toBeVisible();
  await expect(about(page)).toContainText(
    "You stopped it. Restart goes on in the same conversation.",
  );
  await expect(about(page)).toContainText("such as with nohup, can still run");
  await expect(page.getByRole("button", { name: "Stop", exact: true })).toHaveCount(0);
  await page.getByRole("button", { name: "Restart" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Restart" }).click();
  await expect(about(page)).toContainText("Starting");
  expect(workspace.agent("ag_1").asked).toEqual(["stop", "restart"]);

  await about(page).getByRole("button", { name: "Close" }).click();
  await expect(page.getByRole("dialog")).toContainText("saved as a patch first");
  await page.getByRole("dialog").getByRole("button", { name: "Close" }).click();
  await expect(about(page)).toContainText("Everything was committed.");
  await expect(page.getByRole("textbox")).toHaveCount(0);
  await page.goto("/#/agents");
  await expect(page.getByRole("link", { name: /kestrel/ })).toHaveCount(0);
  await page.getByLabel("Show closed agents").check();
  await expect(page.getByRole("link", { name: /kestrel/ })).toContainText("Closed");
});

test("a stop whose answer got lost is no trouble once the agent has stopped", async ({
  page,
  server,
}) => {
  const { workspace } = server;
  workspace.addWorksite(REPO);
  workspace.addAgent(REPO, OPERATOR);
  workspace.setState("ag_1", { state: "working" });
  await page.goto("/#/agents/ag_1");
  await expect.poll(() => server.feeds.size).toBe(1);
  server.loseNextAnswer = true;
  const lost = page.waitForEvent("requestfailed");
  await page.getByRole("button", { name: "Stop", exact: true }).click();
  await lost;
  await expect(about(page)).toContainText("You stopped it.");
  await expect(page.getByRole("alert")).toHaveCount(0);
});

test("a stop says what may still run, for as long as the agent is stopped", async ({
  page,
  server,
}) => {
  const { workspace } = server;
  workspace.addWorksite(REPO);
  workspace.addAgent(REPO, OPERATOR);
  workspace.agent("ag_1").left = "7 still runs";
  await page.goto("/#/agents/ag_1");
  await page.getByRole("button", { name: "Stop", exact: true }).click();
  await expect(about(page)).toContainText("You stopped it.");
  await expect(page.getByRole("alert")).toHaveText("7 still runs");
  await page.getByRole("button", { name: "Restart" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Restart" }).click();
  await expect(about(page)).toContainText("Starting");
  await expect(page.getByRole("alert")).toHaveCount(0);
});

test("an agent that waits at its terminal is seen and answered there", async ({ page, server }) => {
  const { workspace } = server;
  workspace.addWorksite(REPO);
  workspace.addAgent(REPO, OPERATOR);
  await page.goto("/#/agents");
  await expect.poll(() => server.feeds.size).toBe(1);
  workspace.setState("ag_1", { state: "blocked", on: "permission", line: "Run make?" });
  const row = page.getByRole("link", { name: /kestrel/ });
  await expect(row).toContainText("Blocked");
  await row.click();
  await expect(about(page)).toContainText("It asks for permission at its terminal. Run make?");
  workspace.agent("ag_1").screen = "Run make?\n> Yes\n  No";
  await page.getByRole("button", { name: "Terminal" }).click();
  await expect(page.getByRole("region", { name: "Terminal screen" })).toContainText("> Yes");
  await page.getByRole("button", { name: "Press Down" }).click();
  await page.getByRole("button", { name: "Press Enter" }).click();
  await expect.poll(() => workspace.agent("ag_1").asked).toEqual(["down", "enter"]);
});

test("an agent shows its state and the ticket it holds", async ({ page, server }) => {
  const { workspace } = server;
  workspace.addWorksite(REPO);
  workspace.addAgent(REPO, OPERATOR);
  workspace.file({ worksite: REPO, title: "Fix it", body: "Why." });
  workspace.act(REPO, 1, { action: "promote" });
  workspace.act(REPO, 1, { action: "claim" }, OPERATOR);
  workspace.setState("ag_1", { state: "done" });
  await page.goto("/#/agents");
  const row = page.getByRole("link", { name: /kestrel/ });
  await expect(row).toContainText("#1");
  // In the words of what keeps the terminals. Going after it is the Foreman's part.
  await expect(row).toContainText("Done");
});

test("a ticket is assigned to a job, unless somebody took it meanwhile", async ({
  page,
  server,
}) => {
  const { workspace } = server;
  workspace.addWorksite(REPO);
  workspace.addAgent(REPO, FOREMAN);
  workspace.addAgent(REPO, OPERATOR);
  workspace.file({ worksite: REPO, title: "Fix it", body: "Why." });
  await page.goto(`/#/tickets/1?worksite=${encodeURIComponent(REPO)}`);
  await expect(page.getByRole("button", { name: "Make ready", exact: true })).toBeVisible();
  await expect(page.getByRole("button", { name: "Assign" })).toHaveCount(0);
  workspace.act(REPO, 1, { action: "promote" });
  await page.getByRole("button", { name: "Assign" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByLabel("Job").selectOption("kestrel");
  await expect(dialog.getByRole("option")).toHaveText(["Choose one", "kestrel"]);
  workspace.act(REPO, 1, { action: "claim" }, FOREMAN);
  await dialog.getByRole("button", { name: "Assign" }).click();
  await expect(dialog.getByRole("alert")).toContainText("Somebody else holds this ticket now");
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await page.getByRole("button", { name: "Assign" }).click();
  await dialog.getByLabel("Job").selectOption("kestrel");
  await dialog.getByRole("button", { name: "Assign" }).click();
  await expect(dialog).toHaveCount(0);
  expect(workspace.tickets[0]?.assigned_to?.name).toBe("kestrel");
});

test("with no job to assign to, the person is told how to get one", async ({ page, server }) => {
  const { workspace } = server;
  workspace.addWorksite(REPO);
  workspace.file({ worksite: REPO, title: "Fix it", body: "Why." });
  workspace.act(REPO, 1, { action: "promote" });
  await page.goto(`/#/tickets/1?worksite=${encodeURIComponent(REPO)}`);
  await page.getByRole("button", { name: "Assign" }).click();
  // Only a Foreman opens jobs. The page of the agents has no button for it.
  await expect(page.getByRole("dialog")).toContainText("Ask the Foreman in a channel to open one.");
});

test("an assignment whose answer got lost is made once", async ({ page, server }) => {
  const { workspace } = server;
  workspace.addWorksite(REPO);
  workspace.addAgent(REPO, OPERATOR);
  workspace.file({ worksite: REPO, title: "Fix it", body: "Why." });
  workspace.act(REPO, 1, { action: "promote" });
  await page.goto(`/#/tickets/1?worksite=${encodeURIComponent(REPO)}`);
  await page.getByRole("button", { name: "Assign" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByLabel("Job").selectOption("kestrel");
  await dialog.getByLabel(/^What to say/).fill("Mind the tests.");
  server.loseNextAnswer = true;
  await dialog.getByRole("button", { name: "Assign" }).click();
  await expect(dialog.getByRole("alert")).toBeVisible();
  await dialog.getByRole("button", { name: "Assign" }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByText("Mind the tests.")).toHaveCount(1);
});

test("a Foreman's notes are read on its page, and struck ones when asked for", async ({
  page,
  server,
}) => {
  const { workspace } = server;
  workspace.addWorksite(REPO);
  workspace.addAgent(REPO, OPERATOR);
  workspace.addAgent(REPO, FOREMAN);
  workspace.note("ag_2", "Old way.", { struck_at: Date.now(), struck_reason: "replaced" });
  workspace.note("ag_2", "Ask before merging.", { standing_rule: true, evidence: "It said so." });
  await page.goto("/#/agents/ag_1");
  await expect(about(page)).toContainText("Idle");
  await expect(page.getByRole("button", { name: "Notes" })).toHaveCount(0);
  await page.goto("/#/agents/ag_2");
  await page.getByRole("button", { name: "Notes" }).click();
  const notes = page.getByRole("list", { name: "Notes" }).getByRole("listitem");
  await expect(notes).toHaveCount(1);
  await expect(notes).toContainText("S2 Standing rule");
  await expect.poll(() => server.feeds.size).toBe(1);
  workspace.note("ag_2", "The newest one.");
  await expect(notes.first()).toContainText("The newest one.");
  await page.getByLabel("Show struck notes").check();
  await expect(notes).toHaveCount(3);
  await expect(notes.last()).toContainText("replaced");
});

test("no page of an agent is wider than its screen", async ({ page, server }) => {
  const { workspace } = server;
  workspace.addWorksite(REPO);
  workspace.addAgent(REPO, OPERATOR);
  const long = "wide".repeat(100);
  const kept = workspace.agent("ag_1");
  kept.screen = long;
  kept.transcript.push(
    { kind: "told", at: null, text: "Look at `this`." },
    { kind: "called", at: Date.now(), call: "c", tool: "shell", arguments: { run: long } },
    { kind: "failed", at: null, text: long },
  );
  workspace.setState("ag_1", { state: "failed", line: long });
  await page.goto("/#/agents/ag_1");
  await expect(entries(page)).toHaveCount(3);
  for (const name of ["Session", "Terminal"]) {
    await page.getByRole("button", { name, exact: true }).click();
    await expectToFit(page, name);
  }
});

test("an agent from before an upgrade says so quietly, until it is restarted", async ({
  page,
  server,
}) => {
  const { workspace } = server;
  workspace.addWorksite(REPO);
  workspace.addAgent(REPO, OPERATOR);
  workspace.addAgent(REPO, FOREMAN);
  workspace.agent("ag_1").agent.outdated = true;
  const said = "Started before the last upgrade. Restart it to get the new version.";
  const list = page.getByRole("region", { name: "repo", exact: true });

  // The one with the mark is counted neither as waiting nor as anything else on the button.
  await page.goto("/#/board");
  const agents = page.getByRole("button", { name: /^Agents/ });
  await expect(agents).toBeVisible();
  await expect(agents).not.toContainText(/\d/);

  await page.goto("/#/agents");
  await expect(list.getByRole("link", { name: /kestrel/ })).toContainText(said);
  await expect(list.getByRole("link", { name: /Foreman/ })).not.toContainText(said);
  await expectToFit(page, "the list with the mark");

  await list.getByRole("link", { name: /kestrel/ }).click();
  await expect(about(page).getByText(said)).toBeVisible();
  await expect(about(page).getByRole("button", { name: "Restart" })).toBeVisible();
  await expectToFit(page, "the page with the mark");

  await page.evaluate(() => Object.assign(window, { notReloaded: true }));
  await about(page).getByRole("button", { name: "Restart" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Restart" }).click();
  await expect(page.getByText(said).filter({ visible: true })).toHaveCount(0);
  expect(await page.evaluate(() => "notReloaded" in window)).toBe(true);
});
