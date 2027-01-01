import type { Locator, Route } from "@playwright/test";
import { expect, expectToFit, type Page, test } from "./stand";

const REPO = "/work/repo";
const TWO = [
  {
    name: "one",
    version: "1.2",
    problem: null,
    offers: {
      models: [
        { name: "a/model:x", label: "Model X", group: "a", efforts: ["low", "high"] },
        { name: "a/tiny", label: "Tiny", group: "a", efforts: ["low"] },
        { name: "b/big", label: "Big", group: "b", efforts: [] },
      ],
      models_problem: null,
      efforts: ["low", "high"],
      subagent_model: true,
      subagent_effort: true,
    },
  },
  {
    name: "two",
    version: null,
    problem: "two is signed out: sign in on the machine",
    offers: {
      models: [],
      models_problem: "two did not list its models",
      efforts: ["some", "all"],
      subagent_model: true,
      subagent_effort: false,
    },
  },
];
const UNSET = { model: null, effort: null };
const NONE = {
  foreman: UNSET,
  job_high: UNSET,
  job_default: UNSET,
  job_low: UNSET,
  checker: UNSET,
  summary: UNSET,
  subagents: UNSET,
};
const X = { model: "a/model:x", effort: "low" };

const save = (page: Page | Locator) => page.getByRole("button", { name: "Save", exact: true });
const discard = (page: Page) => page.getByRole("button", { name: "Discard" });
const tabs = (page: Page) => page.getByRole("navigation", { name: "Settings" });
const tab = (page: Page, name: string) => tabs(page).getByRole("link", { name });
const area = (page: Page, name: string) => page.getByRole("group", { name, exact: true });
const card = (page: Page, name: string) => page.getByRole("region", { name, exact: true });
const chosen = (picker: Locator) => picker.locator("option:checked");
const nextChange = async (page: Page) => {
  const sent = await page.waitForRequest((request) => request.method() === "PATCH");
  return sent.postDataJSON();
};

test("each tab has an address, and the first one opens without", async ({ page }) => {
  await page.goto("/#/settings");
  await expect(tab(page, "Agents")).toHaveAttribute("aria-current", "page");
  await expect(area(page, "Foreman")).toBeVisible();
  for (const [name, address] of [
    ["Worksites", "worksites"],
    ["Look", "look"],
    ["Upkeep", "upkeep"],
    ["Agents", "agents"],
  ] as const) {
    await tab(page, name).click();
    await expect(page).toHaveURL(new RegExp(`#/settings/${address}$`));
    await page.reload();
    await expect(tab(page, name)).toHaveAttribute("aria-current", "page");
    await expect(tabs(page).locator("[aria-current]")).toHaveCount(1);
  }
  await page.goto("/#/settings/nowhere");
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Not found");
});

test("another engine brings its own models, and the first one's are kept", async ({
  page,
  server,
}) => {
  const { workspace } = server;
  workspace.engines = TWO;
  workspace.setSettings({
    models: {
      one: { ...NONE, foreman: X },
      two: { ...NONE, foreman: { model: "gone", effort: "odd" } },
    },
  });
  await page.goto("/#/settings");
  const foreman = area(page, "Foreman");
  const [engine, model, effort] = ["Engine", "Model", "Effort"].map((name) =>
    foreman.getByRole("combobox", { name, exact: true }),
  ) as [Locator, Locator, Locator];
  await expect(engine).toHaveValue("one");
  await expect(chosen(model)).toHaveText("Model X");
  await expect(model.locator("optgroup")).toHaveCount(2);
  await expect(save(page)).toHaveCount(0);

  await engine.selectOption("two");
  await expect(foreman).toContainText("Not ready: two is signed out");
  await expect(foreman).toContainText("two did not list its models");
  // What the file names and the engine does not list stays.
  await expect(chosen(model)).toHaveText("gone (not in the list)");
  await expect(chosen(effort)).toHaveText("odd (not for this model)");
  await expect(model.locator("option").first()).toHaveText("Engine default");
  await model.selectOption("");
  await expect(chosen(model)).toHaveText("Engine default");
  await expect(save(page)).toBeVisible();

  await engine.selectOption("one");
  await expect(chosen(model)).toHaveText("Model X");
  await expect(chosen(effort)).toHaveText("low");
  await engine.selectOption("two");
  await expect(chosen(model)).toHaveText("Engine default");
  const sent = nextChange(page);
  await save(page).click();
  expect(await sent).toEqual({
    version: "2",
    engines: { foreman: "two", operator: null, checker: null },
    models: {
      one: { ...NONE, foreman: X },
      two: { ...NONE, foreman: { model: null, effort: "odd" } },
    },
  });
  await expect(page.getByText("Saved.")).toBeVisible();
  await expect(save(page)).toHaveCount(0);
});

test("levels that come to the same are said once on a worksite", async ({ page, server }) => {
  server.workspace.engines = TWO;
  server.workspace.addWorksite(REPO);
  await page.goto("/#/settings/worksites");
  await page.getByRole("button", { name: "Edit: repo" }).click();
  const jobs = page.getByRole("dialog").getByRole("region", { name: "Jobs" });
  await expect(jobs).toContainText("Models: engine default");
  await expect(jobs).not.toContainText("High:");
});

test("a worksite keeps its engine when the one for all is changed", async ({ page, server }) => {
  const { workspace } = server;
  workspace.engines = TWO;
  workspace.addWorksite(REPO);
  const all = { foreman: "one", operator: "one", checker: "one" };
  workspace.setSettings({ engines: all, worksite_engines: { [REPO]: all } });
  await page.goto("/#/settings");
  await area(page, "Jobs")
    .getByRole("combobox", { name: "Engine", exact: true })
    .selectOption("two");
  await save(page).click();
  await expect(page.getByText("Saved.")).toBeVisible();
  await expect(area(page, "Jobs")).toContainText("Different in repo");
  await tab(page, "Worksites").click();
  await expect(card(page, "repo")).toContainText("Engineone");
  expect(workspace.settings.worksite_engines[REPO]).toEqual(all);
});

test("what is changed back is no change", async ({ page, server }) => {
  server.workspace.engines = TWO;
  await page.goto("/#/settings");
  const engine = area(page, "Checker").getByRole("combobox", { name: "Engine", exact: true });
  await engine.selectOption("two");
  await expect(save(page)).toBeVisible();
  await engine.selectOption("one");
  await expect(save(page)).toHaveCount(0);
});

test("a level of a Job without a model or an effort takes Default's", async ({
  page,
  server,
  isMobile,
}) => {
  server.workspace.engines = TWO;
  await page.goto("/#/settings");
  const jobs = area(page, "Jobs");
  const of = (level: string, field = "model") => jobs.getByLabel(`${level} ${field}`);
  await expect(chosen(of("Default"))).toHaveText("Engine default");
  for (const level of ["High", "Low"]) {
    await expect(chosen(of(level))).toHaveText("Same as Default");
    await expect(chosen(of(level, "effort"))).toHaveText("Same as Default");
  }
  await of("Default").selectOption("Model X");
  await of("Default", "effort").selectOption("high");
  for (const level of ["High", "Low"]) {
    await expect(chosen(of(level))).toHaveText("Model X (same as Default)");
    await expect(chosen(of(level, "effort"))).toHaveText("high (same as Default)");
  }
  // In sight under each picker, which may cut a long name. On a phone, Default's own model is in sight whole as well.
  const [model, effort] = ["Same as Default: Model X", "Same as Default: high"];
  await expect(jobs.locator(".levels .area-from:visible")).toHaveText(
    isMobile ? [model, effort, "Model X", model, effort] : [model, effort, model, effort],
  );
  await of("High").selectOption("Tiny");
  // Only what the model takes can be chosen. What it takes from Default is said as it is.
  await expect(of("High", "effort").locator("option")).toHaveText([
    "high (same as Default)",
    "low",
  ]);
  await expect(chosen(of("Default"))).toHaveText("Model X");
  await of("Low").selectOption("Big");
  await expect(of("Low", "effort")).toHaveCount(0);
  await expect(jobs).toContainText("No effort to set");
  const sent = nextChange(page);
  await save(page).click();
  expect(await sent).toEqual({
    version: "1",
    models: {
      one: {
        ...NONE,
        job_high: { model: "a/tiny", effort: null },
        job_default: { model: "a/model:x", effort: "high" },
        job_low: { model: "b/big", effort: null },
      },
    },
  });
});

// Two models that share their first word, as two versions of one family do. A phone cuts the picker to that word.
const SHARED_FIRST_WORD = [
  {
    name: "one",
    version: "1.2",
    problem: null,
    offers: {
      models: [
        {
          name: "atlas/large-5.6",
          label: "Atlas Large 5.6",
          group: "atlas",
          efforts: ["low", "high"],
        },
        {
          name: "atlas/small-5.6",
          label: "Atlas Small 5.6",
          group: "atlas",
          efforts: ["low", "high"],
        },
      ],
      models_problem: null,
      efforts: ["low", "high"],
      subagent_model: true,
      subagent_effort: true,
    },
  },
];

test("a phone shows the full name of each level's own model, which the picker cuts", async ({
  page,
  server,
  isMobile,
}) => {
  test.skip(
    !isMobile,
    "a desktop picker has the whole name, so the line under it is only for a phone",
  );
  const { workspace } = server;
  workspace.engines = SHARED_FIRST_WORD;
  workspace.setSettings({
    models: {
      one: {
        ...NONE,
        job_high: { model: "atlas/large-5.6", effort: null },
        job_default: { model: "atlas/small-5.6", effort: null },
      },
    },
  });
  await page.goto("/#/settings");
  const jobs = area(page, "Jobs");
  await expect(chosen(jobs.getByLabel("High model"))).toHaveText("Atlas Large 5.6");
  await expect(chosen(jobs.getByLabel("Default model"))).toHaveText("Atlas Small 5.6");
  // Each level's line in sight, in the order of the levels: High, Default, then Low, which takes Default's.
  await expect(jobs.locator(".levels .area-from:visible")).toHaveText([
    "Atlas Large 5.6",
    "Same as Default: engine default",
    "Atlas Small 5.6",
    "Same as Default: Atlas Small 5.6",
    "Same as Default: engine default",
  ]);
  await expectToFit(
    page,
    "the levels of a Job on a phone, with two models that share a first word",
  );
});

test("a phone shows the full name of the model of a Foreman, a Checker and every part", async ({
  page,
  server,
  isMobile,
}) => {
  test.skip(
    !isMobile,
    "a desktop picker has the whole name, so the line under it is only for a phone",
  );
  const { workspace } = server;
  workspace.engines = SHARED_FIRST_WORD;
  workspace.addWorksite(REPO);
  const large = { model: "atlas/large-5.6", effort: null };
  const small = { model: "atlas/small-5.6", effort: null };
  workspace.setSettings({
    engines: { foreman: "one", operator: "one", checker: "one" },
    models: { one: { ...NONE, foreman: large, checker: small } },
  });
  await page.goto("/#/settings");
  const lines = (within: Locator) => within.locator(".area-from:visible");
  const foreman = area(page, "Foreman");
  await expect(lines(foreman)).toHaveText(["Atlas Large 5.6"]);
  await expect(lines(area(page, "Checker"))).toHaveText(["Atlas Small 5.6"]);

  // A part that has no model of its own names the one it takes, and then its own.
  await foreman.getByRole("button", { name: "Channel summaries" }).click();
  const summaries = area(page, "Channel summaries");
  await expect(lines(summaries)).toHaveText(["Same as the Foreman: Atlas Large 5.6"]);
  await summaries.getByLabel("Model").selectOption("Atlas Small 5.6");
  await expect(lines(summaries)).toHaveText(["Atlas Small 5.6"]);
  const jobs = area(page, "Jobs");
  await jobs.getByRole("button", { name: "Subagents" }).click();
  const subagents = jobs.getByRole("group", { name: "Subagents" });
  await subagents.getByLabel("Model").selectOption("Atlas Large 5.6");
  await expect(lines(subagents)).toHaveText(["Atlas Large 5.6"]);
  await expectToFit(page, "the settings on a phone, with models that share a first word");

  // In a worksite's dialog, also what is taken from what is set everywhere.
  await discard(page).click();
  await page.goto("/#/settings/worksites");
  await page.getByRole("button", { name: "Edit: repo" }).click();
  const dialog = page.getByRole("dialog", { name: "repo" });
  for (const [title, model] of [
    ["Foreman", "Atlas Large 5.6"],
    ["Checker", "Atlas Small 5.6"],
  ] as const) {
    await dialog.getByRole("button", { name: `Configure: ${title}` }).click();
    const here = dialog.getByRole("region", { name: title });
    await expect(lines(here).filter({ hasText: model })).toHaveText(`As everywhere: ${model}`);
    await here.getByLabel("Model").selectOption("Atlas Large 5.6");
    await expect(lines(here).filter({ hasText: "Atlas" })).toHaveText("Atlas Large 5.6");
  }
});

test("a model id the engine does not list stays inside a worksite's dialog on a phone", async ({
  page,
  server,
  isMobile,
}) => {
  test.skip(!isMobile, "the line under a picker is only shown on a phone");
  const { workspace } = server;
  workspace.engines = TWO;
  workspace.addWorksite(REPO);
  const id = "accounts/fireworks/models/qwen3p5-coder";
  workspace.setSettings({
    worksite_models: { [REPO]: { one: { ...NONE, job_high: { model: id, effort: null } } } },
  });
  await page.goto("/#/settings/worksites");
  await page.getByRole("button", { name: "Edit: repo" }).click();
  const dialog = page.getByRole("dialog", { name: "repo" });
  const line = dialog.getByRole("region", { name: "Jobs" }).locator(".levels .area-from:visible");
  await expect(line.first()).toHaveText(id);
  // A long word that the line cannot break makes the dialog, and then the page, wider than the screen.
  const wider = (locator: Locator) =>
    locator.evaluate((element) => element.scrollWidth > element.clientWidth + 1);
  expect(await wider(line.first())).toBe(false);
  expect(await wider(dialog)).toBe(false);
  await expect
    .poll(() => page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth))
    .toBe(true);
});

test("summaries and subagents get a model of their own only when somebody wants that", async ({
  page,
  server,
}) => {
  const { workspace } = server;
  workspace.engines = TWO;
  workspace.setSettings({ engines: { foreman: "one", operator: "two", checker: "one" } });
  await page.goto("/#/settings");
  const foreman = area(page, "Foreman");
  await foreman.getByLabel("Model").selectOption("Model X");
  await foreman.getByRole("button", { name: "Channel summaries" }).click();
  const summaries = area(page, "Channel summaries");
  await expect(chosen(summaries.getByLabel("Model"))).toHaveText("Model X (same as the Foreman)");
  await summaries.getByLabel("Model").selectOption("Tiny");
  await summaries.getByRole("button", { name: "Same as the Foreman" }).click();
  await expect(summaries).toHaveCount(0);
  await expect(foreman.getByRole("button", { name: "Channel summaries" })).toBeVisible();

  // What an engine cannot do has no field.
  const jobs = area(page, "Jobs");
  await jobs.getByRole("button", { name: "Subagents" }).click();
  const subagents = jobs.getByRole("group", { name: "Subagents" });
  await expect(subagents.getByLabel("Model")).toBeVisible();
  await expect(subagents.getByLabel("Effort")).toHaveCount(0);

  // On one engine they share a model, which stands with the Jobs.
  await expect(foreman.getByRole("button", { name: "Subagents" })).toBeVisible();
  await jobs.getByRole("combobox", { name: "Engine", exact: true }).selectOption("one");
  await expect(foreman.getByRole("button", { name: "Subagents" })).toHaveCount(0);
  await subagents.getByLabel("Model").selectOption("Tiny");
  await expect(subagents).toContainText("The Foreman's subagents use this too");
  await expect(foreman).toContainText("Its subagents use what is set under Jobs");
});

test("changes on two tabs are saved at once, and nothing else is sent", async ({
  page,
  server,
}) => {
  server.workspace.engines = TWO;
  await page.goto("/#/settings/upkeep");
  const minutes = page.getByLabel("Minutes a check may take");
  await expect(minutes).toHaveValue("60");
  await expect(save(page)).toHaveCount(0);
  await minutes.fill("90");
  await expect(page.getByText("Not saved yet: Upkeep")).toBeVisible();
  await tab(page, "Agents").click();
  await area(page, "Jobs")
    .getByRole("combobox", { name: "Engine", exact: true })
    .selectOption("two");
  await expect(page.getByText("Not saved yet: Agents, Upkeep")).toBeVisible();
  await expect(tabs(page).getByRole("img", { name: "not saved yet" })).toHaveCount(2);
  await tab(page, "Look").click();
  const sent = nextChange(page);
  await save(page).click();
  expect(await sent).toEqual({
    version: "1",
    engines: { foreman: null, operator: "two", checker: null },
    check_minutes: 90,
  });
  await expect(page.getByText("Saved.")).toBeVisible();
  await page.goto("/#/settings/agents");
  await page.reload();
  await expect(
    area(page, "Jobs").getByRole("combobox", { name: "Engine", exact: true }),
  ).toHaveValue("two");
  await tab(page, "Upkeep").click();
  await expect(minutes).toHaveValue("90");
});

test("Discard gives up the changes of every tab", async ({ page, server }) => {
  server.workspace.engines = TWO;
  await page.goto("/#/settings");
  const model = area(page, "Checker").getByLabel("Model");
  await model.selectOption("Tiny");
  await tab(page, "Upkeep").click();
  const backups = page.getByLabel("Daily backups to keep");
  await backups.fill("");
  await discard(page).click();
  await expect(backups).toHaveValue("7");
  await expect(discard(page)).toHaveCount(0);
  await tab(page, "Agents").click();
  await expect(chosen(model)).toHaveText("Engine default");
  expect(server.calls).not.toContain("PATCH /api/v1/settings");
});

test("a number that makes no sense is not sent, and its tab is shown", async ({ page, server }) => {
  await page.goto("/#/settings/upkeep");
  const minutes = page.getByLabel("Minutes a check may take");
  for (const wrong of ["", "0", "1.5"]) {
    await minutes.fill(wrong);
    await tab(page, "Look").click();
    await save(page).click();
    await expect(page).toHaveURL(/#\/settings\/upkeep$/);
    await expect(page.getByRole("alert")).toContainText("has to be a whole number, 1 or more");
    await expect(minutes).toBeFocused();
    await expect(minutes).toHaveValue(wrong);
  }
  expect(server.calls).not.toContain("PATCH /api/v1/settings");
  await minutes.fill("5");
  await expect(page.getByRole("alert")).toHaveCount(0);
  await save(page).click();
  await expect(page.getByText("Saved.")).toBeVisible();
});

test("a worksite is given models of its own, and gives them up", async ({ page, server }) => {
  const { workspace } = server;
  workspace.engines = TWO;
  workspace.addWorksite(REPO);
  const jobs = { job_high: X, job_low: { model: "b/big", effort: null } };
  workspace.setSettings({ models: { one: { ...NONE, ...jobs } } });
  await page.goto("/#/settings/worksites");
  await expect(card(page, "repo")).toContainText("Engineone");
  const change = page.getByRole("button", { name: "Edit: repo" });
  await change.click();
  const dialog = page.getByRole("dialog", { name: "repo" });
  const here = dialog.getByRole("region", { name: "Jobs" });
  // The engine of each area is there to be chosen, and nothing else is.
  await expect(dialog.locator("select")).toHaveCount(3);
  await expect(chosen(here.getByRole("combobox", { name: "Engine", exact: true }))).toHaveText(
    "one",
  );
  await expect(
    here.getByRole("combobox", { name: "Engine", exact: true }).locator("option"),
  ).toHaveText(["one", "two (not ready)"]);
  await expect(here).toContainText(
    "Models: High: Model X, low effort. Default: engine default. Low: Big",
  );
  await here.getByRole("button", { name: "Configure: Jobs" }).click();
  await expect(chosen(here.getByLabel("High model"))).toHaveText("Model X (as everywhere)");
  await expect(chosen(here.getByLabel("Default model"))).toHaveText("Engine default");
  await here.getByLabel("High model").selectOption("Tiny");
  const none = here.getByLabel("High model").locator("option").first();
  await expect(none).toHaveText("Model X (as everywhere)");
  await save(dialog).click();
  await expect(dialog).toHaveCount(0);
  const mine = { ...NONE, job_high: { model: "a/tiny", effort: null } };
  expect(workspace.settings.worksite_models).toEqual({ [REPO]: { one: mine } });
  await expect(card(page, "repo")).toContainText("High: Tiny, low effort");

  await tab(page, "Agents").click();
  await expect(area(page, "Foreman")).not.toContainText("Different in");
  await area(page, "Jobs").getByRole("button", { name: "repo" }).click();
  await here.getByRole("button", { name: "Use the same models as everywhere" }).click();
  await expect(here).toContainText("Models: High: Model X");
  await save(dialog).click();
  await expect(dialog).toHaveCount(0);
  expect(workspace.settings.worksite_models).toEqual({ [REPO]: { one: NONE } });
  await expect(area(page, "Jobs")).not.toContainText("Different in");
});

test("a worksite has its own folders, and gives them up", async ({ page, server }) => {
  const { workspace } = server;
  workspace.engines = TWO;
  workspace.addWorksite(REPO);
  const other = { foreman: "one", operator: null, checker: null };
  // The file may name one that Hopper does not have.
  workspace.setSettings({ worksite_engines: { "/work/other": other } });
  await page.goto("/#/settings/worksites");
  await expect(card(page, "/work/other")).toContainText("Engine");
  const change = page.getByRole("button", { name: "Edit: repo" });
  await change.click();
  const dialog = page.getByRole("dialog", { name: "repo" });
  const checker = dialog.getByRole("region", { name: "Checker" });
  await checker.getByRole("combobox", { name: "Engine", exact: true }).selectOption("two");
  await dialog.getByLabel("Folder for working copies").fill("/big/copies");
  await dialog.getByLabel("Working copies have only some folders").check();
  await dialog.getByLabel("Folders besides the worksite's own").fill("libs/shared\n\n docs ");
  await save(dialog).click();
  await expect(dialog).toHaveCount(0);
  await expect(card(page, "repo")).toContainText("the worksite's own folder, libs/shared, docs");
  expect(workspace.settings.worksite_engines).toEqual({
    "/work/other": other,
    [REPO]: { foreman: "one", operator: "one", checker: "two" },
  });
  expect(workspace.settings.copies).toEqual({
    [REPO]: { folder: "/big/copies", only: ["libs/shared", "docs"] },
  });

  await change.click();
  await dialog.getByLabel("Folder for working copies").fill("");
  await dialog.getByLabel("Working copies have only some folders").uncheck();
  await save(dialog).click();
  await expect(dialog).toHaveCount(0);
  expect(workspace.settings.copies).toEqual({ [REPO]: { folder: null, only: null } });
});

test("an empty picker of a worksite says in sight where its value comes from", async ({
  page,
  server,
  isMobile,
}) => {
  const { workspace } = server;
  workspace.engines = TWO;
  workspace.addWorksite(REPO);
  workspace.setSettings({ models: { one: { ...NONE, job_high: X } } });
  await page.goto("/#/settings/worksites");
  await page.getByRole("button", { name: "Edit: repo" }).click();
  const jobs = page.getByRole("dialog").getByRole("region", { name: "Jobs" });
  await jobs.getByRole("button", { name: "Configure: Jobs" }).click();
  // Wide enough, only a level that takes Default's says so under its picker as well.
  const words = jobs.locator(".area-from:visible");
  const [everywhere, engine] = ["As everywhere", "Engine default"];
  const usual = "Same as Default: engine default";
  // On a phone, a model that is taken from what is set everywhere is named, since the picker cuts it.
  const all = [`${everywhere}: Model X`, everywhere, engine, engine, usual, usual];
  await expect(words).toHaveText(isMobile ? all : [usual, usual]);
  await jobs.getByLabel("High model").selectOption("Tiny");
  // On a phone, the High line shows the model Tiny in full.
  await expect(words).toHaveText(isMobile ? ["Tiny", ...all.slice(1)] : [usual, usual]);
  // The Default of this worksite is what its other levels take.
  await jobs.getByLabel("Default model").selectOption("Big");
  await expect(chosen(jobs.getByLabel("Low model"))).toHaveText("Big (same as Default)");
  await expect(words.filter({ hasText: "Same as Default: Big" })).toHaveCount(1);
});

test("what waits in the tabs outlasts a worksite's own change, and hides no other one", async ({
  page,
  server,
}) => {
  const { workspace } = server;
  workspace.engines = TWO;
  workspace.addWorksite(REPO);
  const saveWorksite = async (folder: string) => {
    await tab(page, "Worksites").click();
    await page.getByRole("button", { name: "Edit: repo" }).click();
    const dialog = page.getByRole("dialog");
    await dialog.getByLabel("Folder for working copies").fill(folder);
    await save(dialog).click();
    await expect(dialog).toHaveCount(0);
  };
  await page.goto("/#/settings/upkeep");
  const backups = page.getByLabel("Daily backups to keep");
  await backups.fill("3");
  await saveWorksite("/mine");
  await save(page).click();
  await expect(page.getByText("Saved.")).toBeVisible();
  expect(workspace.settings.backups).toBe(3);
  expect(workspace.settings.copies[REPO]?.folder).toBe("/mine");

  // Somebody changes the file after that, and the page has read it again by the time of Save.
  await tab(page, "Upkeep").click();
  await backups.fill("4");
  await saveWorksite("/other");
  workspace.setSettings({ backups: 9, log_days: 9 });
  const reads = () => server.calls.filter((call) => call === "GET /api/v1/settings").length;
  const before = reads();
  await server.stop();
  await server.start();
  await expect.poll(reads, { timeout: 15_000 }).toBeGreaterThan(before);
  await tab(page, "Upkeep").click();
  await expect(page.getByLabel("Days of the request log to keep")).toHaveValue("9");
  await save(page).click();
  await expect(page.getByRole("alert")).toContainText("changed meanwhile");
  expect(workspace.settings.backups).toBe(9);
});

const ENGINES = "**/api/v1/engines";
// All that the file says, and what a person can do with it. The engines' answer only adds what there is to choose.
for (const [how, stop] of [
  ["never answer", () => {}],
  [
    "cannot be asked",
    (route: Route) =>
      route.fulfill({ status: 500, json: { error: "internal", message: "no engines" } }),
  ],
] as const) {
  test(`all that is set can be seen and changed while the engines ${how}`, async ({
    page,
    server,
  }) => {
    const { workspace } = server;
    workspace.engines = TWO;
    workspace.addWorksite(REPO);
    const big = { model: "big", effort: "high" };
    workspace.setSettings({
      engines: { foreman: "two", operator: null, checker: "gone" },
      models: {
        one: { ...NONE, job_high: X, subagents: { model: "small", effort: null } },
        two: { ...NONE, foreman: { model: "m", effort: null }, summary: big },
      },
      worksite_engines: { [REPO]: { foreman: null, operator: "two", checker: null } },
      worksite_models: {
        [REPO]: { one: { ...NONE, job_low: X }, two: { ...NONE, job_high: big } },
      },
      copies: { [REPO]: { folder: "/copies", only: ["libs"] } },
      setup: { [REPO]: "make", "/only/in/the/file": "make all" },
      hosts: ["job.example.net"],
      waits_for_restart: ["port"],
    });
    await page.route(ENGINES, stop);
    const picker = (within: Locator, name: string) =>
      within.getByRole("combobox", { name, exact: true });
    const part = (within: Locator, name: string) =>
      within.getByRole("group", { name, exact: true });

    // Agents: the engine of each area, also where none is set, and its models by the names in the file.
    await page.goto("/#/settings");
    const [foreman, jobs, checker] = ["Foreman", "Jobs", "Checker"].map((name) => area(page, name));
    if (!foreman || !jobs || !checker) throw new Error("no areas");
    await expect(page.getByText("Restart Hopper for the new port to count.")).toBeVisible();
    await expect(picker(foreman, "Engine")).toHaveValue("two");
    await expect(picker(foreman, "Model").first()).toHaveValue("m");
    await expect(picker(part(foreman, "Channel summaries"), "Model")).toHaveValue("big");
    await expect(picker(jobs, "Engine")).toHaveValue("one");
    await expect(picker(jobs, "High model")).toHaveValue("a/model:x");
    await expect(picker(jobs, "High effort")).toHaveValue("low");
    await expect(picker(part(jobs, "Subagents"), "Model")).toHaveValue("small");
    await expect(jobs).not.toContainText("No effort to set");
    await expect(jobs).toContainText("Different in repo");
    await expect(chosen(picker(checker, "Engine"))).toHaveText("gone (not in this Hopper)");
    await picker(foreman, "Engine").selectOption("one");
    await picker(jobs, "High model").selectOption("");
    await picker(checker, "Engine").selectOption("one");
    await expect(picker(checker, "Engine")).toHaveValue("one");
    await tab(page, "Upkeep").click();
    await expect(names(page)).toContainText("job.example.net");
    await page.getByLabel("Daily backups to keep").fill("3");
    await page.getByLabel("Daily backups to keep").press("Enter");
    await expect(page.getByText("Saved.")).toBeVisible();
    expect(workspace.settings.engines).toEqual({ foreman: "one", operator: null, checker: "one" });
    expect(workspace.settings.models.one?.job_high).toEqual({ model: null, effort: "low" });
    expect(workspace.settings.backups).toBe(3);

    // Worksites: all that each has of its own, also for an engine that does not work there.
    await tab(page, "Worksites").click();
    await expect(card(page, "/only/in/the/file")).toContainText("make all");
    const repo = card(page, "repo");
    for (const words of [
      "Jobs two",
      "High: big, high effort. Default: engine default. Low: engine default",
      "Kept for one",
      "Jobs low: a/model:x, low effort",
      "/copies",
      "the worksite's own folder, libs",
      "make",
    ]) {
      await expect(repo).toContainText(words);
    }
    await page.getByRole("button", { name: "Edit: repo" }).click();
    const dialog = page.getByRole("dialog");
    const own = (name: string) => dialog.getByRole("region", { name, exact: true });
    await expect(picker(own("Foreman"), "Engine")).toHaveValue("one");
    await expect(picker(own("Jobs"), "Engine")).toHaveValue("two");
    await expect(picker(own("Jobs"), "High model")).toHaveValue("big");
    await picker(own("Jobs"), "High effort").selectOption("");
    await own("Foreman")
      .getByRole("button", { name: /^Configure:/ })
      .click();
    await picker(own("Foreman"), "Engine").selectOption("two");
    await picker(own("Jobs"), "Engine").selectOption("one");
    await expect(picker(own("Jobs"), "Low model")).toHaveValue("a/model:x");
    await save(dialog).click();
    await expect(dialog).toHaveCount(0);
    expect(workspace.settings.worksite_engines[REPO]).toEqual({
      foreman: "two",
      operator: "one",
      checker: "one",
    });
    expect(workspace.settings.worksite_models[REPO]?.two?.job_high).toEqual({
      model: "big",
      effort: null,
    });
    await expect(repo).toContainText("Kept for two");
    await expectToFit(page, "worksites");

    // The answer comes after all, and adds what there is to choose.
    await page.unroute(ENGINES);
    await page.reload();
    await tab(page, "Agents").click();
    await expect(chosen(picker(jobs, "Engine"))).toHaveText("one");
    await expect(picker(jobs, "High model").locator("option", { hasText: "Tiny" })).toHaveCount(1);
  });
}

test("back goes through the tabs, and out to where the panel of agents was open", async ({
  page,
  server,
}) => {
  server.workspace.addWorksite(REPO);
  await page.goto("/#/board?agents=list");
  const panel = page.locator(".agents-panel");
  await expect(panel).toBeVisible();
  await page.evaluate(() => {
    location.hash = "#/settings";
  });
  await tab(page, "Look").click();
  await tab(page, "Upkeep").click();
  for (const name of ["Look", "Agents"]) {
    await page.goBack();
    await expect(tab(page, name)).toHaveAttribute("aria-current", "page");
  }
  await page.goBack();
  await expect(page).toHaveURL(/#\/board\?agents=list$/);
  await expect(panel).toBeVisible();
});

test("Enter in a number saves", async ({ page, server }) => {
  await page.goto("/#/settings/upkeep");
  const backups = page.getByLabel("Daily backups to keep");
  await backups.fill("3");
  await backups.press("Enter");
  await expect(page.getByText("Saved.")).toBeVisible();
  expect(server.workspace.settings.backups).toBe(3);
});

test("a change made in the file meanwhile is shown and not written over", async ({
  page,
  server,
}) => {
  const { workspace } = server;
  workspace.addWorksite(REPO);
  await page.goto("/#/settings/upkeep");
  const backups = page.getByLabel("Daily backups to keep");
  await backups.fill("3");
  workspace.setSettings({ backups: 5 });
  await save(page).click();
  await expect(page.getByRole("alert")).toContainText("changed meanwhile");
  await expect(backups).toHaveValue("5");
  expect(workspace.settings.backups).toBe(5);
  await backups.fill("3");
  await expect(page.getByRole("alert")).toHaveCount(0);
  await save(page).click();
  await expect(page.getByText("Saved.")).toBeVisible();
  expect(workspace.settings.backups).toBe(3);

  // The same in the form of a worksite, which stays open with what was written in it.
  await tab(page, "Worksites").click();
  await page.getByRole("button", { name: "Edit: repo" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByLabel("Folder for working copies").fill("/mine");
  workspace.setSettings({ copies: { [REPO]: { folder: "/theirs", only: null } } });
  for (let n = 0; n < 2; n += 1) {
    await save(dialog).click();
    await expect(dialog.getByRole("alert")).toContainText("changed meanwhile");
  }
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expect(card(page, "repo")).toContainText("/theirs");
});

test("a worksite's set-up command is set, changed and removed, and the rest stays", async ({
  page,
  server,
}) => {
  const { workspace } = server;
  workspace.addWorksite(REPO);
  workspace.addWorksite("/work/other");
  const theirs = "make\n  make seed";
  workspace.setSettings({
    setup: { "/work/other": theirs },
    copies: { "/work/other": { folder: "/theirs", only: null } },
    hosts: ["job.example.net"],
    backups: 3,
  });
  const untouched = () => {
    const { setup, copies, hosts, backups } = workspace.settings;
    expect(setup["/work/other"]).toBe(theirs);
    expect(copies["/work/other"]).toEqual({ folder: "/theirs", only: null });
    expect([hosts, backups]).toEqual([["job.example.net"], 3]);
  };
  await page.goto("/#/settings/worksites");
  await expect(card(page, "repo").locator(".command")).toHaveCount(0);
  await expect(card(page, "other").locator(".command")).toHaveText(theirs, {
    useInnerText: true,
  });

  const dialog = page.getByRole("dialog");
  const field = dialog.getByRole("textbox", { name: "Set-up command" });
  /** Saves the dialog of `repo` with what `write` does in it, and answers with what was sent. */
  const change = async (write: () => Promise<void>) => {
    await page.getByRole("button", { name: "Edit: repo" }).click();
    await write();
    const sent = nextChange(page);
    await save(dialog).click();
    await expect(dialog).toHaveCount(0);
    return sent;
  };

  for (const command of ["pnpm install", "pnpm install\npnpm build"]) {
    await change(() => field.fill(command));
    expect(workspace.settings.setup[REPO]).toBe(command);
    await expect(card(page, "repo").locator(".command")).toHaveText(command, {
      useInnerText: true,
    });
    untouched();
  }

  // What is saved beside it names no command.
  const sent = await change(() => dialog.getByLabel("Folder for working copies").fill("/mine"));
  expect(sent).not.toHaveProperty("setup");
  expect(workspace.settings.setup[REPO]).toBe("pnpm install\npnpm build");

  await change(() => field.fill("  "));
  expect(workspace.settings.setup).toEqual({ "/work/other": theirs });
  await expect(card(page, "repo")).not.toContainText("Set up with");
  untouched();
});

test("what only the file can change is shown, with where it is", async ({ page, server }) => {
  const { workspace } = server;
  workspace.addWorksite(REPO);
  workspace.setSettings({
    port: 7000,
    hosts: ["job.example.net"],
    setup: { [REPO]: "pnpm install" },
    waits_for_restart: ["port"],
  });
  await page.goto("/#/settings/upkeep");
  const file = page.getByRole("region", { name: "Only in the file" });
  await expect(file).toContainText("/home/me/.config/hopper/settings.json");
  await expect(file).toContainText("7000");
  await expect(names(page)).toContainText("job.example.net");
  await expect(file.getByRole("textbox")).toHaveCount(0);
  await expect(page.getByText("Restart Hopper for the new port to count.")).toBeVisible();
  await tab(page, "Worksites").click();
  await expect(card(page, "repo")).toContainText("pnpm install");
});

const names = (page: Page) => page.getByRole("region", { name: "Names" });
const takeAway = (page: Page, name: string) =>
  page.getByRole("button", { name: `Take away ${name}`, exact: true });

test("a name is added and taken away, and counts at once", async ({ page, server }) => {
  const { workspace } = server;
  await page.goto("/#/settings/upkeep");
  await expect(names(page)).toContainText("No other names yet.");
  // What waits to be saved stays waiting, and can still be saved after.
  await page.getByLabel("Daily backups to keep").fill("3");

  const long = `${"long".repeat(30)}.example.net`;
  for (const name of ["box.example.net", long]) {
    await page.getByLabel("Another name").fill(name);
    await page.getByLabel("Another name").press("Enter");
    await expect(takeAway(page, name)).toBeVisible();
    await expect(page.getByLabel("Another name")).toHaveValue("");
  }
  expect(workspace.settings.hosts).toEqual(["box.example.net", long]);
  expect(workspace.settings.backups).toBe(7);
  await expectToFit(page, "names");

  await takeAway(page, long).click();
  await expect(takeAway(page, long)).toHaveCount(0);
  await expect(page.getByRole("dialog")).toHaveCount(0);
  expect(workspace.settings.hosts).toEqual(["box.example.net"]);

  await save(page).click();
  await expect(page.getByText("Saved.")).toBeVisible();
  expect([workspace.settings.backups, workspace.settings.hosts]).toEqual([3, ["box.example.net"]]);
});

test("taking away the name that the browser is on asks first", async ({
  page,
  context,
  server,
}) => {
  const { workspace } = server;
  // A browser reaches this machine under any name that ends in `.localhost`.
  const url = server.url.replace("127.0.0.1", "box.localhost");
  await context.addCookies([{ name: "hopper_session", value: server.newSession(), url }]);
  workspace.setSettings({ hosts: ["box.localhost"] });
  await page.goto(`${url}/#/settings/upkeep`);

  await takeAway(page, "box.localhost").click();
  const dialog = page.getByRole("dialog");
  await expect(dialog).toContainText("locked out");
  await expect(dialog).toContainText(`hopper link ${url}`);
  await expectToFit(page, "the question");
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expect(dialog).toHaveCount(0);
  expect(workspace.settings.hosts).toEqual(["box.localhost"]);

  await takeAway(page, "box.localhost").click();
  await dialog.getByRole("button", { name: "Take it away" }).click();
  await expect(dialog).toHaveCount(0);
  expect(workspace.settings.hosts).toEqual([]);
});

test("a file that is broken is said, and nothing can be changed", async ({ page, server }) => {
  server.workspace.addWorksite(REPO);
  server.workspace.setSettings({ problem: "read settings.json: expected a comma" });
  await page.goto("/#/settings/upkeep");
  await expect(page.getByRole("alert")).toContainText("expected a comma");
  await expect(page.getByLabel("Daily backups to keep")).toBeDisabled();
  await tab(page, "Worksites").click();
  await page.getByRole("button", { name: "Edit: repo" }).click();
  await expect(
    page.getByRole("dialog").getByRole("combobox", { name: "Engine", exact: true }).first(),
  ).toBeDisabled();
  await page.getByRole("dialog").getByRole("button", { name: "Cancel" }).click();
  await tab(page, "Agents").click();
  await expect(
    area(page, "Foreman").getByRole("combobox", { name: "Engine", exact: true }),
  ).toBeDisabled();
});

test("a visit later shows what the file says by then", async ({ page, server }) => {
  await page.goto("/#/settings/upkeep");
  const backups = page.getByLabel("Daily backups to keep");
  await expect(backups).toHaveValue("7");
  await page.getByRole("link", { name: "Board", exact: true }).click();
  server.workspace.setSettings({ backups: 2 });
  await page.getByRole("link", { name: "Settings", exact: true }).click();
  await tab(page, "Upkeep").click();
  await expect(backups).toHaveValue("2");
});

test("nothing is wider than the screen", async ({ page, server }) => {
  const { workspace } = server;
  workspace.addWorksite(REPO);
  workspace.engines = TWO;
  workspace.setSettings({
    file: `/home/${"long".repeat(30)}/settings.json`,
    copies: { [REPO]: { folder: `/${"deep".repeat(30)}`, only: null } },
    setup: { [REPO]: `make ${"wide".repeat(30)}\nmake seed` },
  });
  await page.goto("/#/settings/worksites");
  await expect(card(page, "repo")).toContainText("deep");
  await expectToFit(page, "worksites");
  await page.getByRole("button", { name: "Edit: repo" }).click();
  await expect(page.getByRole("textbox", { name: "Set-up command" })).toBeVisible();
  await expectToFit(page, "a worksite's dialog");
  await page.getByRole("dialog").getByRole("button", { name: "Cancel" }).click();
  await tab(page, "Upkeep").click();
  await expect(page.getByLabel("Daily backups to keep")).toBeVisible();
  await expectToFit(page, "upkeep");
  await tab(page, "Agents").click();
  await area(page, "Jobs").getByRole("button", { name: "Subagents" }).click();
  await expectToFit(page, "agents");
});
