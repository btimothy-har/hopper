import { expect, expectToFit, type Page, test, WIDE_FONT } from "./stand";
import { FOREMAN } from "./workspace";

const REPO = "/work/repo";
const card = (page: Page) => page.getByRole("region", { name: "repo", exact: true });
const item = (page: Page, name: string) => card(page).getByRole("listitem", { name, exact: true });
const lever = (page: Page, name: string) => page.getByRole("switch", { name: `${name} is on` });

test("a worksite lists its routines, and one without any says nothing of them", async ({
  page,
  server,
}) => {
  const { workspace } = server;
  workspace.addWorksite(REPO);
  workspace.addWorksite("/work/other");
  // Only the file names this one, so Hopper cannot be asked for its routines.
  workspace.setSettings({ setup: { "/work/unknown": "make" } });
  workspace.addAgent(REPO, FOREMAN);
  workspace.addRoutine(REPO, "Morning look", {
    words: "Look at the open pull requests.\nThen at the board.",
    last_run_at: Date.UTC(2026, 5, 1, 6, 0),
  });
  workspace.addRoutine(REPO, "Week's end", { days: ["friday"], time: "16:30", next_at: null });
  await page.goto("/#/settings/worksites");

  const morning = item(page, "Morning look");
  await expect(morning).toContainText("Look at the open pull requests.");
  await expect(morning).toContainText("Every day at 08:00 (Europe/Berlin), in #general");
  await expect(morning).toContainText("Last run on 1 Jun 2026 at 08:00");
  await expect(morning).not.toContainText("Paused");
  await expect(lever(page, "Morning look")).toBeChecked();
  const week = item(page, "Week's end");
  await expect(week).toContainText("Fridays at 16:30 (Europe/Berlin), in #general");
  await expect(week).toContainText("Has not run yet");
  await expect(lever(page, "Week's end")).not.toBeChecked();
  await expect(page.getByRole("heading", { name: "Routines" })).toHaveCount(1);
  await expect(page.getByRole("alert")).toHaveCount(0);
});

test("a routine is switched off and on", async ({ page, server }) => {
  const { workspace } = server;
  workspace.addWorksite(REPO);
  workspace.addRoutine(REPO, "Morning look");
  await page.goto("/#/settings/worksites");
  const on = lever(page, "Morning look");
  await on.click();
  await expect(on).not.toBeChecked();
  await expect(on).toHaveAttribute("aria-busy", "false");
  expect(workspace.routines[0]?.next_at).toBeNull();
  await expect(on).toBeFocused();
  // Enter in it does not save the settings around it.
  await on.press("Enter");
  await on.press("Space");
  await expect(on).toBeChecked();
  await expect(on).toHaveAttribute("aria-busy", "false");
  expect(workspace.routines[0]?.next_at).not.toBeNull();
  await expect(page.getByText("Saved.")).toHaveCount(0);
});

test("a refusal is shown beside the switch, which goes back", async ({ page, server }) => {
  const { workspace } = server;
  workspace.addWorksite(REPO);
  workspace.addRoutine(REPO, "Morning look");
  await page.goto("/#/settings/worksites");
  const on = lever(page, "Morning look");
  await expect(on).toBeChecked();
  // Not from the server's memory, since the page may read the list again at any time.
  const refused = { error: "not_found", message: "there is no such routine: it was taken away" };
  await page.route("**/api/v1/routines/*", (route) =>
    route.fulfill({ status: 404, json: refused }),
  );
  await on.click();
  await expect(item(page, "Morning look").getByRole("alert")).toContainText("taken away");
  await expect(on).toBeChecked();
});

test("a routine is taken away once that is confirmed", async ({ page, server }) => {
  const { workspace } = server;
  workspace.addWorksite(REPO);
  workspace.addRoutine(REPO, "Morning look");
  workspace.addRoutine(REPO, "Week's end");
  await page.goto("/#/settings/worksites");
  const dialog = page.getByRole("dialog", { name: "Take away Morning look?" });
  await page.getByRole("button", { name: "Take away Morning look" }).click();
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expect(dialog).toHaveCount(0);
  expect(workspace.routines).toHaveLength(2);
  await page.getByRole("button", { name: "Take away Morning look" }).click();
  await dialog.getByRole("button", { name: "Take away" }).click();
  await expect(item(page, "Morning look")).toHaveCount(0);
  await expect(item(page, "Week's end")).toBeVisible();
  expect(workspace.routines.map(({ name }) => name)).toEqual(["Week's end"]);

  await page.getByRole("button", { name: "Take away Week's end" }).click();
  workspace.routines = [];
  const last = page.getByRole("dialog");
  await last.getByRole("button", { name: "Take away" }).click();
  await expect(last.getByRole("alert")).toContainText("taken away");
});

test("a paused routine says why, and follows what changes", async ({ page, server }) => {
  const { workspace } = server;
  workspace.addWorksite(REPO);
  const channel = workspace.addChannel(REPO, "mornings");
  workspace.addRoutine(REPO, "Morning look", { channel: "mornings" });
  await page.goto("/#/settings/worksites");
  const morning = item(page, "Morning look");
  await expect(morning).toContainText("Paused while there is no Foreman");
  workspace.addAgent(REPO, FOREMAN);
  await expect(morning).not.toContainText("Paused");
  workspace.setState("ag_2", { state: "stopped" });
  await expect(morning).toContainText("Paused while the Foreman is stopped");
  workspace.setState("ag_2", { state: "idle" });
  await expect(morning).not.toContainText("Paused");
  const archive = (archived: boolean) =>
    workspace.route({
      method: "PATCH",
      path: `/api/v1/channels/${channel}`,
      query: new URLSearchParams(),
      body: { archived },
    });
  archive(true);
  await expect(morning).toContainText("Paused while its channel is archived");
  archive(false);
  await expect(morning).not.toContainText("Paused");
});

test("long names and words stay within the page", async ({ page, server }) => {
  const { workspace } = server;
  workspace.addWorksite(REPO);
  workspace.addRoutine(REPO, "Everything_that_got_stuck_or_waits_for_somebody_since_last", {
    words: `Look at ${"https://example.net/a-very-long-address/".repeat(6)} and say what is new.`,
    channel: "a-channel-with-a-name-that-goes-on-for-a-while",
    zone: "America/Argentina/ComodRivadavia",
    days: ["monday", "tuesday", "wednesday", "thursday", "saturday", "sunday"],
  });
  await page.addInitScript(() => localStorage.setItem("hopper:text", "larger"));
  await page.goto("/#/settings/worksites");
  await page.addStyleTag({ content: WIDE_FONT });
  await page.getByRole("switch").scrollIntoViewIfNeeded();
  await expect(page.getByRole("switch")).toBeInViewport({ ratio: 1 });
  await expectToFit(page, "routines");
  const wide = await page
    .locator(".routines, .routines *")
    .evaluateAll((parts) => parts.filter((part) => part.scrollWidth > part.clientWidth + 1).length);
  expect(wide).toBe(0);
});
