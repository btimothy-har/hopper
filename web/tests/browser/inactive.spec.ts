import { expect, expectToFit, type Page, test } from "./stand";
import { FOREMAN, OPERATOR } from "./workspace";

const REPO = "/work/repo";
const OTHER = "/work/other";
const card = (page: Page, name: string) => page.getByRole("region", { name, exact: true });

test("a worksite is made inactive, is gone from the lists, and comes back", async ({
  page,
  server,
}) => {
  const { workspace } = server;
  workspace.addWorksite(REPO);
  workspace.addWorksite(OTHER);
  workspace.addAgent(REPO, FOREMAN);
  workspace.addAgent(REPO, OPERATOR);
  workspace.file({ worksite: REPO, title: "Kept ticket", body: "Do it." });
  await page.goto("/#/settings/worksites");

  await page.getByRole("button", { name: "Make inactive: repo" }).click();
  const dialog = page.getByRole("dialog", { name: "Make repo inactive" });
  await expect(dialog).toContainText("This stops the Foreman and kestrel.");
  await expectToFit(page, "the dialog");
  await dialog.getByRole("button", { name: "Make inactive" }).click();

  await expect(page.getByRole("heading", { name: "Inactive" })).toBeVisible();
  await expect(card(page, "repo")).toContainText(REPO);
  await expect(page.getByRole("button", { name: "Make inactive: repo" })).toHaveCount(0);
  await expect(page.getByText("stay stopped until you press Restart")).toBeVisible();
  await expect(page.getByText(/\b(hide|remove|delete)\b/i)).toHaveCount(0);
  await expectToFit(page, "the settings");

  await page.goto("/#/board");
  await expect(page.getByRole("heading", { name: "Board" })).toBeVisible();
  await expect(page.getByText("Kept ticket")).toHaveCount(0);

  await page.goto(`/#/tickets/1?worksite=${encodeURIComponent(REPO)}`);
  await expect(page.getByText("This worksite is inactive")).toBeVisible();
  await expectToFit(page, "an old link");
  await page.getByRole("link", { name: "Settings, under Worksites" }).click();

  await page.getByRole("button", { name: "Make active: repo" }).click();
  await expect(page.getByRole("button", { name: "Make inactive: repo" })).toBeVisible();
  await page.goto(`/#/tickets/1?worksite=${encodeURIComponent(REPO)}`);
  await expect(page.getByRole("heading", { name: /Kept ticket/ })).toBeVisible();
});

test("an old link to a channel or an agent of an inactive worksite says what it is", async ({
  page,
  server,
}) => {
  const { workspace } = server;
  workspace.addWorksite(REPO);
  const general = workspace.addChannel(REPO, "plans");
  workspace.addAgent(REPO, FOREMAN);
  workspace.makeInactive(REPO);
  for (const address of [`/#/channels/${general}`, "/#/agents/ag_2"]) {
    await page.goto(address);
    await expect(page.getByText("This worksite is inactive")).toBeVisible();
    await expect(page.getByRole("alert")).toHaveCount(0);
  }
});
