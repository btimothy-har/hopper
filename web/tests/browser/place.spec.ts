import { expect, expectToFit, type Page, test, WIDE_FONT } from "./stand";
import { FOREMAN, OPERATOR } from "./workspace";

const OLD = "/Users/me/projects/customers/a-rather-long-name-of-a-customer/shop";
const NEW = "/Users/me/work/customers/a-rather-long-name-of-a-customer/web-shop";
const at = (path: string, worksite: string) => `/#/${path}worksite=${encodeURIComponent(worksite)}`;
const button = (page: Page, name: string) => page.getByRole("button", { name, exact: true });

/** Checks that the dialog and all in it keep to the width there is, and that none of its parts lie on each other. */
async function expectDialogToFit(page: Page, what: string): Promise<void> {
  await expectToFit(page, what);
  const wrong = await page.getByRole("dialog").evaluate((dialog) => {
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
  await page.addStyleTag({ content: WIDE_FONT });

  await button(page, "Name and folder: shop").click();
  const edit = page.getByRole("dialog", { name: "Name and folder of shop" });
  await expectDialogToFit(page, "the name and the folder");
  await edit.getByRole("textbox", { name: /^Name/ }).fill("web shop");
  await edit.getByRole("button", { name: "Save" }).click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(page.getByRole("heading", { name: "web shop" })).toBeVisible();

  await button(page, "Name and folder: web shop").click();
  const again = page.getByRole("dialog", { name: "Name and folder of web shop" });
  await again.getByRole("textbox", { name: /^Folder/ }).fill("/work/other");
  await again.getByRole("button", { name: "Next" }).click();
  await expect(again.getByRole("alert")).toContainText("is the worksite other already");
  await expectDialogToFit(page, "a refusal");
  await again.getByRole("textbox", { name: /^Folder/ }).fill(NEW);
  await again.getByRole("button", { name: "Next" }).click();

  const sure = page.getByRole("dialog", { name: "Change the folder of web shop" });
  await expect(sure).toContainText("This is the same repository.");
  await expect(sure).toContainText("This restarts the Foreman and kestrel once.");
  await expect(sure).toContainText(OLD);
  await expect(sure).toContainText(NEW);
  await expectDialogToFit(page, "before the yes");
  await sure.getByRole("button", { name: "Change the folder" }).click();

  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(page.getByRole("region", { name: "web shop", exact: true })).toContainText(NEW);
  await expectToFit(page, "the settings");
});

test("where nobody can tell whether it is the same repository, the person has to be sure", async ({
  page,
  server,
}) => {
  const { workspace } = server;
  workspace.addWorksite(OLD, "shop");
  workspace.makeInactive(OLD);
  workspace.kinds.set(NEW, "unknown");
  await page.goto("/#/settings/worksites");
  await page.addStyleTag({ content: WIDE_FONT });
  await button(page, "Name and folder: shop").click();
  await page
    .getByRole("dialog")
    .getByRole("textbox", { name: /^Folder/ })
    .fill(NEW);
  await button(page, "Next").click();

  const sure = page.getByRole("dialog", { name: "Change the folder of shop" });
  await expect(sure).toContainText("Hopper cannot tell whether this is the same repository.");
  await expect(sure).toContainText("No agent runs in it now");
  await expectDialogToFit(page, "the question whether the person is sure");
  const yes = sure.getByRole("button", { name: "Change the folder" });
  await yes.click();
  await expect(sure).toBeVisible();
  expect(workspace.worksites[0]?.key).toBe(OLD);
  await sure.getByRole("checkbox").check();
  await yes.click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(page.getByRole("region", { name: "shop", exact: true })).toContainText(NEW);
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
  await page.goto("/#/agents/ag_2");
  await expect(page.getByText(`${OLD}, is not there`)).toBeVisible();
  await expectToFit(page, "the Foreman's page");
  await page.getByRole("link", { name: "Settings, under Worksites" }).click();
  await expect(button(page, "Name and folder: shop")).toBeVisible();
});

test("a name changes with the folder, and not when that is refused", async ({ page, server }) => {
  const { workspace } = server;
  workspace.addWorksite(OLD, "My shop");
  await page.goto("/#/settings/worksites");
  const ask = async (name: string) => {
    await button(page, "Name and folder: My shop").click();
    const edit = page.getByRole("dialog");
    await edit.getByRole("textbox", { name: /^Name/ }).fill(name);
    await edit.getByRole("textbox", { name: /^Folder/ }).fill(NEW);
    await edit.getByRole("button", { name: "Next" }).click();
    await button(page, "Change the folder").click();
  };
  workspace.refusesChange = "try again shortly";
  await ask("Another name");
  await expect(page.getByRole("dialog").getByRole("alert")).toContainText("try again shortly");
  await button(page, "Cancel").click();
  expect(workspace.worksites[0]).toMatchObject({ key: OLD, label: "My shop" });

  workspace.refusesChange = null;
  await ask("");
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(page.getByRole("region", { name: "web-shop", exact: true })).toContainText(NEW);
});
