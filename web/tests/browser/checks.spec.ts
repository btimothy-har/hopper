import type { Blueprint, Check } from "../../src/wire";
import { expect, expectToFit, type Page, test } from "./stand";
import type { StandIn } from "./stand-in";
import { OPERATOR } from "./workspace";

const REPO = "/work/repo";
const MINUTE = 60_000;

const run = (number: number, ago: number, took: number | null): Check => {
  const started_at = Date.now() - ago * MINUTE;
  const ended_at = took === null ? null : started_at + took * MINUTE;
  return { number, used: [], started_at, ended_at, limit_ms: 60 * MINUTE };
};

/** A blueprint whose second step is being checked for the second time. */
function blueprint(): Extract<Blueprint, { stage: "checking" }> {
  const rest = { criteria: ["It works"], looks: 0, look_due: true, items: [], result: null };
  // A check from before times were kept, then one that a restarted server ran again.
  const old: Check = { number: 1, used: [], started_at: null, ended_at: null, limit_ms: null };
  return {
    id: 1,
    worksite: REPO,
    operator: OPERATOR,
    goals: ["The goal stays between the Operator and its Foreman"],
    tickets: [1],
    stage: "checking",
    check: 3,
    count: 3,
    steps: [
      { ...rest, kind: "build", goal: "First", ended: { how: "passed" }, checks: [old] },
      {
        ...rest,
        kind: "build",
        goal: "Second",
        ended: null,
        checks: [run(2, 90, 60), run(3, 30, null), run(3, 4.5, null)],
      },
    ],
    created_at: 1,
    updated_at: 1,
  };
}

async function open(page: Page, server: StandIn): Promise<void> {
  server.workspace.addWorksite(REPO);
  server.workspace.addAgent(REPO, OPERATOR);
  server.workspace.keepBlueprint(blueprint());
  await page.goto("/#/agents/ag_1");
}

const about = (page: Page) => page.getByRole("region", { name: "About this agent" });

test("a Job's page says which look runs and how long each earlier one took", async ({
  page,
  server,
}) => {
  await open(page, server);

  await expect(about(page)).toContainText(
    "Step 2 is being checked: look 2, running for 4 minutes.",
  );
  await about(page).getByText("How long the checks took").click();
  await expect(about(page)).toContainText("Step 1, look 1: its time was not kept");
  await expect(about(page)).toContainText("Step 2, look 1: took 60 minutes");
  await expect(about(page)).toContainText("Step 2, look 2: cut off when the server ended");
  // Nothing of the blueprint itself.
  await expect(about(page)).not.toContainText("The goal stays");
  await expectToFit(page, "the checks");

  const held = blueprint();
  const [first, second] = held.steps;
  if (!first || !second) throw new Error("two steps");
  second.checks = [run(2, 90, 60), run(3, 30, null), run(3, 12, 12)];
  server.workspace.keepBlueprint({
    ...held,
    stage: "held",
    hold: 4,
    because: { kind: "not_settled" },
  });
  await expect(about(page)).not.toContainText("is being checked");
  await expect(about(page)).toContainText("Step 2, look 2: took 12 minutes");
});

test("a Job that waits for its check shows as working and says which step is checked", async ({
  page,
  server,
}) => {
  await open(page, server);
  server.workspace.setState("ag_1", { state: "working" });
  await expect(about(page)).toContainText("Working");
  await expect(about(page)).toContainText("Step 2 is being checked");

  // In the list of agents too, and in the panel beside a channel.
  await page.goto("/#/agents");
  const list = page.locator(".sidebar").getByRole("link", { name: /kestrel/ });
  await expect(list).toContainText("Working");
  await expect(list).toContainText("Step 2 is being checked");
  await page.goto("/#/channels/1");
  await page.getByRole("button", { name: /^Agents/ }).click();
  const row = page.locator(".agents-panel").getByRole("link", { name: /kestrel/ });
  await expect(row).toContainText("Working");
  await expect(row.getByText("Step 2 is being checked")).toBeInViewport({ ratio: 1 });
  await expectToFit(page, "the panel");

  // Its call was cut off, and the check goes on.
  server.workspace.setState("ag_1", { state: "idle" });
  await expect(row).toContainText("Idle");
  await expect(row).toContainText("Step 2 is being checked");
  const passed = blueprint();
  server.workspace.keepBlueprint({ ...passed, stage: "working" } as Blueprint);
  await expect(row).not.toContainText("is being checked");
});

test("the record of a check opens from the Job's page, and says what it cannot promise", async ({
  page,
  server,
}) => {
  await open(page, server);
  const at = Date.now();
  // The second step's only run that ended.
  server.workspace.records.set("1/steps/2/checks/1", [
    { kind: "called", at, call: "a", tool: "Bash", arguments: { command: "cat sum.txt" } },
    { kind: "returned", at: at + 192_000, call: "a", text: "key: [hidden]", failed: false },
    { kind: "called", at, call: "b", tool: "Bash", arguments: { command: "sleep 9000" } },
  ]);
  await about(page).getByText("How long the checks took").click();
  await page.getByRole("button", { name: "What it did in step 2, look 1, run 1" }).click();

  const record = page.getByRole("region", { name: "What the Checker did" });
  await expect(record).toContainText("step 2, look 1");
  await expect(record).toContainText("One of an unknown form can get through");
  const calls = record.getByRole("listitem");
  await expect(calls.first()).toContainText("done, 3m 12s");
  await expect(calls.last()).toContainText("no answer yet");
  await calls.first().getByText("Bash").click();
  await expect(record.getByText("cat sum.txt")).toBeVisible();
  await expectToFit(page, "a record");

  // This one was cut off when the server ended.
  await page.getByRole("button", { name: "What it did in step 2, look 2, run 2" }).click();
  await expect(record.getByRole("alert")).toContainText("There is no record of this check");

  await page.getByRole("button", { name: "Back to the session" }).click();
  await expect(record).toBeHidden();
  await expect(page.getByText("Nothing has happened in this session yet.")).toBeVisible();
});
