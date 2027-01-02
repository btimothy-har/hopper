import { addStyle, expect, expectToFit, type Page, test, WIDE_FONT } from "./stand";
import { FOREMAN, OPERATOR } from "./workspace";

const OLD = "/Users/me/projects/customers/a-rather-long-name-of-a-customer/shop";
const NEW = "/Users/me/work/customers/a-rather-long-name-of-a-customer/web-shop";
const at = (path: string, worksite: string) => `/#/${path}worksite=${encodeURIComponent(worksite)}`;
const button = (page: Page, name: string) => page.getByRole("button", { name, exact: true });

/** Checks that the dialog and all in it keep to the width there is, and that none of its parts lie on each other. */
async function expectDialogToFit(page: Page, what: string): Promise<void> {
  await expectToFit(page, what);
  const wrong = await page
    .getByRole("dialog")
    .last()
    .evaluate((dialog) => {
      const room = dialog.getBoundingClientRect();
      const found: string[] = [];
      if (room.left < 0 || room.right > innerWidth) found.push("the dialog");
      if (dialog.scrollWidth > dialog.clientWidth + 1) found.push("what is in the dialog");
      const parts = [...dialog.querySelectorAll("form > *")].map((one) => ({
        name: `${one.tagName} ${one.className}`,
        box: one.getBoundingClientRect(),
      }));
      for (const [index, { name, box }] of parts.entries()) {
        if (box.left < room.left || box.right > room.right) found.push(`${name} sticks out`);
        const next = parts[index + 1];
        if (next && next.box.top < box.bottom - 1) found.push(`${name} lies on ${next.name}`);
      }
      return found;
    });
  expect(wrong, what).toEqual([]);
}

test("a worksite gets another name, and another folder after its repository was moved", async ({
  page,
  server,
}) => {
  const { workspace } = server;
  workspace.addWorksite(OLD, "shop");
  workspace.addWorksite("/work/other");
  workspace.addAgent(OLD, FOREMAN);
  workspace.addAgent(OLD, OPERATOR);
  workspace.file({ worksite: OLD, title: "Kept ticket", body: "Do it." });
  await page.goto("/#/settings/worksites");
  await addStyle(page, WIDE_FONT);

  await button(page, "Edit: shop").click();
  const edit = page.getByRole("dialog", { name: "Edit shop" });
  await expectDialogToFit(page, "the name and the folder");
  await edit.getByRole("textbox", { name: /^Name/ }).fill("web shop");
  await edit.getByRole("button", { name: "Save" }).click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(page.getByRole("heading", { name: "web shop" })).toBeVisible();

  await button(page, "Edit: web shop").click();
  const again = page.getByRole("dialog", { name: "Edit web shop" });
  await again.getByRole("textbox", { name: /^Folder The/ }).fill("/work/other");
  await again.getByRole("button", { name: "Next" }).click();
  await expect(again.getByRole("alert")).toContainText("is the worksite other already");
  await expectDialogToFit(page, "a refusal");
  await again.getByRole("textbox", { name: /^Folder The/ }).fill(NEW);
  await again.getByRole("button", { name: "Next" }).click();

  const sure = page.getByRole("dialog", { name: "Change the folder of web shop" });
  await expect(sure).toContainText("This restarts the Foreman and kestrel once.");
  await expect(sure).toContainText(OLD);
  await expect(sure).toContainText(NEW);
  await expectDialogToFit(page, "before the yes");
  await sure.getByRole("button", { name: "Change the folder" }).click();

  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(page.getByRole("region", { name: "web shop", exact: true })).toContainText(NEW);
  await expectToFit(page, "the settings");
});

test("another repository is taken without a question about it", async ({ page, server }) => {
  const { workspace } = server;
  workspace.addWorksite(OLD, "shop");
  workspace.addAgent(OLD, FOREMAN);
  workspace.others.add(NEW);
  await page.goto("/#/settings/worksites");
  await addStyle(page, WIDE_FONT);
  await button(page, "Edit: shop").click();
  await page
    .getByRole("dialog")
    .getByRole("textbox", { name: /^Folder The/ })
    .fill(NEW);
  await button(page, "Next").click();

  const sure = page.getByRole("dialog", { name: "Change the folder of shop" });
  await expect(sure).toContainText("This restarts the Foreman once.");
  await expect(sure).toContainText("The Foreman gets a new checkout there.");
  await expect(sure).not.toContainText(/same repository|another clone|cannot tell/);
  await expect(sure.getByRole("checkbox")).toHaveCount(0);
  await expectDialogToFit(page, "another repository");
  await sure.getByRole("button", { name: "Change the folder" }).click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(page.getByRole("region", { name: "shop", exact: true })).toContainText(NEW);
});

test("an inactive worksite gets another folder, and nobody is restarted", async ({
  page,
  server,
}) => {
  const { workspace } = server;
  workspace.addWorksite(OLD, "shop");
  workspace.makeInactive(OLD);
  await page.goto("/#/settings/worksites");
  await button(page, "Edit: shop").click();
  await page
    .getByRole("dialog")
    .getByRole("textbox", { name: /^Folder The/ })
    .fill(NEW);
  await button(page, "Next").click();

  const sure = page.getByRole("dialog", { name: "Change the folder of shop" });
  await expect(sure).toContainText("No agent runs in it now");
  await sure.getByRole("button", { name: "Change the folder" }).click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(button(page, "Make active: shop")).toBeVisible();
});

test("old addresses open, and what this browser remembers is still there", async ({
  page,
  server,
}) => {
  const { workspace } = server;
  workspace.addWorksite(OLD, "shop");
  const { number } = workspace.file({ worksite: OLD, title: "Kept ticket", body: "Do it." });
  await page.goto("/#/channels");
  await page.getByRole("button", { name: "shop", exact: true }).click();
  const ticket = `tickets/${number}?alone=1&`;
  await page.goto(at(ticket, OLD));
  await page.getByRole("button", { name: "Close", exact: true }).click();
  await page.getByRole("dialog").locator("textarea").fill("Half written");

  workspace.changeFolder(OLD, NEW);

  await page.goto("/#/agents");
  await page.goto(at(ticket, OLD));
  await expect(page.getByRole("heading", { name: /Kept ticket/ })).toBeVisible();
  await expect(page).toHaveURL(`${at(`tickets/${number}?`, NEW)}&alone=1`);
  await page.getByRole("button", { name: "Close", exact: true }).click();
  await expect(page.getByRole("dialog").locator("textarea")).toHaveValue("Half written");

  await page.goto(at("board?", OLD));
  await expect(page.getByText("Kept ticket")).toBeVisible();
  await expect(page).toHaveURL(at("board?", NEW));
  await page.goto("/#/channels");
  const category = page.getByRole("button", { name: "shop", exact: true });
  await expect(category).toHaveAttribute("aria-expanded", "false");
});

test("the page of a Foreman says where to change a folder that is not there", async ({
  page,
  server,
}) => {
  const { workspace } = server;
  workspace.addWorksite(OLD, "shop");
  workspace.addAgent(OLD, FOREMAN);
  await page.goto("/#/agents/ag_2");
  await expect(page.getByRole("region", { name: "About this agent" })).toBeVisible();
  await expect(page.getByText("is not there")).toHaveCount(0);

  workspace.gone.add(OLD);
  await page.goto("/#/agents");
  // Two addresses at once are one to the app, and it would never leave the page.
  await expect(page.getByRole("region", { name: "About this agent" })).toHaveCount(0);
  await page.goto("/#/agents/ag_2");
  await expect(page.getByText(`${OLD}, is not there`)).toBeVisible();
  await expectToFit(page, "the Foreman's page");
  await page.getByRole("link", { name: "Settings, under Worksites" }).click();
  await expect(button(page, "Edit: shop")).toBeVisible();
});

test("an answer from before the folder went is not the last word on the page of a Foreman", async ({
  page,
  server,
}) => {
  const { workspace } = server;
  workspace.addWorksite(OLD, "shop");
  workspace.addAgent(OLD, FOREMAN);
  // The live feed has everything read again when it connects, which would hide a page that does not ask.
  await page.route("**/api/v1/changes*", (route) => route.abort());
  let arrive = () => {};
  const late = new Promise<void>((resolve) => {
    arrive = resolve;
  });
  let answers = 0;
  await page.route("**/api/v1/worksites/folder?*", async (route) => {
    const response = await route.fetch();
    answers += 1;
    if (answers === 1) await late;
    await route.fulfill({ response });
  });
  const about = page.getByRole("region", { name: "About this agent" });
  await page.goto("/#/agents/ag_2");
  await expect(about).toBeVisible();
  await expect.poll(() => answers).toBe(1);

  workspace.gone.add(OLD);
  await page.goto("/#/agents");
  await expect(about).toHaveCount(0);
  await page.goto("/#/agents/ag_2");
  await expect(about).toBeVisible();
  arrive();
  await expect(page.getByText(`${OLD}, is not there`)).toBeVisible();
});

test("a name changes with the folder, and not when that is refused", async ({ page, server }) => {
  const { workspace } = server;
  workspace.addWorksite(OLD, "My shop");
  await page.goto("/#/settings/worksites");
  const ask = async (name: string) => {
    await button(page, "Edit: My shop").click();
    const edit = page.getByRole("dialog");
    await edit.getByRole("textbox", { name: /^Name/ }).fill(name);
    await edit.getByRole("textbox", { name: /^Folder The/ }).fill(NEW);
    await edit.getByRole("button", { name: "Next" }).click();
    await button(page, "Change the folder").click();
  };
  workspace.refusesChange = "try again shortly";
  await ask("Another name");
  await expect(page.getByRole("dialog").getByRole("alert")).toContainText("try again shortly");
  await expect(page.getByRole("dialog")).toHaveCount(1);
  await button(page, "Cancel").click();
  expect(workspace.worksites[0]).toMatchObject({ key: OLD, label: "My shop" });

  workspace.refusesChange = null;
  await ask("");
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(page.getByRole("region", { name: "web-shop", exact: true })).toContainText(NEW);
});

const engine = (name: string) => ({
  name,
  version: "2.1",
  problem: null,
  offers: null,
});

/** What the page asks the server to change, in the order that it asks. */
function asked(page: Page): string[] {
  const all: string[] = [];
  page.on("request", (request) => {
    const path = new URL(request.url()).pathname.replace("/api/v1/", "");
    if (request.method() !== "GET") all.push(`${request.method()} ${path}`);
  });
  return all;
}

/** Opens a worksite's dialog and changes its name, its folder and the engine of its Jobs. */
async function changeAllThree(page: Page) {
  await button(page, "Edit: shop").click();
  const edit = page.getByRole("dialog", { name: "Edit shop" });
  await edit.getByRole("textbox", { name: /^Name/ }).fill("web shop");
  await edit.getByRole("textbox", { name: /^Folder The/ }).fill(NEW);
  await edit
    .getByRole("region", { name: "Jobs" })
    .getByRole("combobox", { name: "Engine", exact: true })
    .selectOption("two");
  await edit.getByRole("button", { name: "Next" }).click();
  return { edit, sure: page.getByRole("dialog", { name: "Change the folder of shop" }) };
}

test("name, folder and an engine change at once, and nothing is saved before the yes", async ({
  page,
  server,
}) => {
  const { workspace } = server;
  workspace.engines = [engine("one"), engine("two")];
  workspace.addWorksite(OLD, "shop");
  await page.goto("/#/settings/worksites");
  const changes = asked(page);

  const first = await changeAllThree(page);
  await first.sure.getByRole("button", { name: "Cancel" }).click();
  await expect(first.sure).toHaveCount(0);
  await first.edit.getByRole("button", { name: "Cancel" }).click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  expect(changes).toEqual(["POST worksites/folder/look"]);
  expect(workspace.worksites[0]).toMatchObject({ key: OLD, label: "shop" });

  changes.length = 0;
  const { sure } = await changeAllThree(page);
  await sure.getByRole("button", { name: "Change the folder" }).click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  expect(changes).toEqual([
    "POST worksites/folder/look",
    "PATCH settings",
    "POST worksites/folder",
  ]);
  expect(workspace.worksites[0]).toMatchObject({ key: NEW, label: "web shop" });
  await expect(page.getByRole("region", { name: "web shop", exact: true })).toContainText("two");
  await expect(page.locator(".settings-worksite")).toHaveCount(1);
});

test("with the folder as it was, only what changed is saved and nobody is restarted", async ({
  page,
  server,
}) => {
  const { workspace } = server;
  workspace.addWorksite(OLD, "shop");
  await page.goto("/#/settings/worksites");
  const changes = asked(page);
  await button(page, "Edit: shop").click();
  await page
    .getByRole("dialog")
    .getByRole("textbox", { name: /^Set-up command/ })
    .fill("make");
  await page.getByRole("dialog").getByRole("textbox", { name: /^Name/ }).fill("web shop");
  await button(page, "Save").click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  expect(changes).toEqual(["PATCH settings", "PATCH worksites"]);
});

test("what was saved and what was not is said, and what was typed stays", async ({
  page,
  server,
}) => {
  const { workspace } = server;
  workspace.engines = [engine("one"), engine("two")];
  workspace.addWorksite(OLD, "shop");
  workspace.refusesChange = "try again shortly";
  await page.goto("/#/settings/worksites");
  const changes = asked(page);

  const { edit, sure } = await changeAllThree(page);
  await sure.getByRole("button", { name: "Change the folder" }).click();
  await expect(sure).toHaveCount(0);
  await expect(edit.getByRole("alert")).toHaveText(
    "The settings are saved. The folder and the name are not: try again shortly",
  );
  await expect(edit.getByRole("textbox", { name: /^Folder The/ })).toHaveValue(NEW);
  await expect(edit.getByRole("textbox", { name: /^Name/ })).toHaveValue("web shop");
  await expectDialogToFit(page, "half saved");

  // Again, now that it goes: the settings are not sent a second time.
  workspace.refusesChange = null;
  changes.length = 0;
  await edit.getByRole("button", { name: "Next" }).click();
  await sure.getByRole("button", { name: "Change the folder" }).click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  expect(changes).toEqual(["POST worksites/folder/look", "POST worksites/folder"]);
});

for (const list of ["fails", "is late"]) {
  test(`a link to a worksite opens its dialog when the list of worksites ${list}`, async ({
    page,
    server,
  }) => {
    const { workspace } = server;
    workspace.engines = [engine("one"), engine("two")];
    workspace.addWorksite(OLD, "shop");
    workspace.setSettings({
      engines: { foreman: "one", operator: "one", checker: "one" },
      worksite_engines: { [OLD]: { foreman: "one", operator: "two", checker: "one" } },
    });
    // Every read waits until this is called, however many there are.
    let answer = () => {};
    const answered = new Promise<void>((resolve) => {
      answer = resolve;
    });
    await page.route("**/api/v1/worksites", async (route) => {
      if (list === "fails") return route.fulfill({ status: 500, body: "" });
      await answered;
      await route.fallback();
    });
    await page.goto("/#/settings/agents");
    await page.getByRole("group", { name: "Jobs" }).getByRole("button", { name: OLD }).click();
    const dialog = page.getByRole("dialog");
    await expect(dialog.getByRole("region", { name: "Jobs" })).toBeVisible();
    await expect(dialog.getByRole("textbox", { name: /^Name/ })).toHaveCount(0);
    if (list === "fails") return;

    // Once the list is there, the name and the folder join what was typed meanwhile.
    await dialog.getByRole("textbox", { name: /^Set-up command/ }).fill("make");
    answer();
    await expect(dialog.getByRole("textbox", { name: /^Name/ })).toHaveValue("shop");
    await expect(dialog.getByRole("textbox", { name: /^Set-up command/ })).toHaveValue("make");
  });
}
