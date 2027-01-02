import type { Locator } from "@playwright/test";
import { expect, expectToFit, type Page, test, WIDE_FONT } from "./stand";
import { FOREMAN } from "./workspace";

const REPO = "/work/repo";
const LONG = `Versions: when they are published and what is in them. ${"unbroken".repeat(12)}`;

const more = (page: Page, channel: string) =>
  page.getByRole("button", { name: `More for #${channel}` }).click();
const row = (page: Page, channel: string) =>
  page.getByRole("link", { name: new RegExp(`^# ?${channel}`) });

test("a channel is renamed and described, and says so where the person is in it", async ({
  page,
  server,
}) => {
  const { workspace } = server;
  workspace.addWorksite(REPO);
  workspace.addAgent(REPO, FOREMAN);
  const id = workspace.addChannel(REPO, "harbour");
  await page.goto("/#/channels");
  await more(page, "harbour");
  await page.getByRole("button", { name: "Edit #harbour" }).click();
  const dialog = page.getByRole("dialog", { name: "Edit #harbour" });
  await dialog.getByLabel("Name").fill("releases");
  await dialog.getByLabel("Description").fill(LONG);
  await dialog.getByRole("button", { name: "Save" }).click();
  await expect(dialog).toBeHidden();

  await row(page, "releases").click();
  await expect(page).toHaveURL(new RegExp(`channels/${id}$`));
  await expect(page.getByRole("heading", { name: "#releases" })).toBeVisible();
  await expect(page.getByText(LONG)).toBeVisible();
  await page.addStyleTag({ content: WIDE_FONT });
  await expectToFit(page, "a channel with a description");
});

test("general is described and keeps its name, and a name that is taken is said", async ({
  page,
  server,
}) => {
  const { workspace } = server;
  workspace.addWorksite(REPO);
  workspace.addChannel(REPO, "harbour");
  await page.goto("/#/channels");
  await more(page, "general");
  await expect(page.getByRole("button", { name: "Archive #general" })).toHaveCount(0);
  await page.getByRole("button", { name: "Edit #general" }).click();
  let dialog = page.getByRole("dialog", { name: "Edit #general" });
  await expect(dialog.getByLabel("Name")).toBeDisabled();
  await dialog.getByLabel("Description").fill("What fits no other channel");
  await dialog.getByRole("button", { name: "Save" }).click();
  await expect(dialog).toBeHidden();

  await more(page, "harbour");
  await page.getByRole("button", { name: "Edit #harbour" }).click();
  dialog = page.getByRole("dialog", { name: "Edit #harbour" });
  await dialog.getByLabel("Name").fill("general");
  await dialog.getByRole("button", { name: "Save" }).click();
  await expect(dialog.getByRole("alert")).toContainText("another channel has that name");
});

test("a new channel may be described, or not", async ({ page, server }) => {
  server.workspace.addWorksite(REPO);
  await page.goto("/#/channels");
  for (const [name, description] of [
    ["harbour", "When versions are published"],
    ["atlas", ""],
  ] as const) {
    await page.goto("/#/channels");
    await page.getByRole("button", { name: "Open a channel in repo" }).click();
    const dialog = page.getByRole("dialog");
    await dialog.getByLabel("Name").fill(name);
    await dialog.getByLabel("Description").fill(description);
    await dialog.getByRole("button", { name: "Open", exact: true }).click();
    await expect(page.getByRole("heading", { name: `#${name}` })).toBeVisible();
    await expect(page.locator(".channel-about")).toHaveText(description ? [description] : []);
  }
});

// Both stand in the side bar, whose own heading is small and set in.
test("the side bar's dialogs have the title of any dialog", async ({ page, server }) => {
  server.workspace.addWorksite(REPO);
  await page.goto("/#/channels");
  const left = async (what: Locator) => (await what.boundingBox())?.x;
  const check = async () => {
    const dialog = page.getByRole("dialog");
    const title = dialog.getByRole("heading");
    const label = dialog.getByText("Name", { exact: true });
    await expect(title).toBeVisible();
    const size = (what: Locator) =>
      what.evaluate((el) => parseFloat(getComputedStyle(el).fontSize));
    expect(await size(title)).toBeGreaterThan(await size(label));
    expect(await left(title)).toBe(await left(label));
    await dialog.getByRole("button", { name: "Cancel" }).click();
  };
  await page.getByRole("button", { name: "Open a channel in repo" }).click();
  await check();
  await more(page, "general");
  await page.getByRole("button", { name: "Edit #general" }).click();
  await check();
});
