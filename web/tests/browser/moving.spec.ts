import { readFile } from "node:fs/promises";
import { expect, expectToFit, type Page, test, WIDE_FONT } from "./stand";
import { FOREMAN, OPERATOR } from "./workspace";

const REPO = "/work/repo";
const card = (page: Page) => page.getByRole("region", { name: "repo", exact: true });
const dialog = (page: Page) =>
  page.getByRole("dialog", { name: "Add a worksite from another machine" });
const file = (text = "hopper-worksite 1\n") => ({
  name: "Shop.hopper",
  mimeType: "application/octet-stream",
  buffer: Buffer.from(text),
});

/** From the first page to the form, as the person gets there. */
async function open(page: Page) {
  await page.goto("/");
  await page.getByRole("button", { name: "Add a worksite" }).first().click();
  await page.getByRole("button", { name: "Bring one from another machine" }).click();
  await expect(dialog(page)).toBeVisible();
}

test("a worksite without open Jobs is saved as a file at once", async ({ page, server }) => {
  server.workspace.addWorksite(REPO);
  server.workspace.addAgent(REPO, FOREMAN);
  // Only the settings name this one, so there is nothing to export.
  server.workspace.setSettings({ setup: { "/work/unknown": "make" } });
  await page.goto("/#/settings/worksites");
  await expect(page.getByRole("button", { name: /^Export/ })).toHaveCount(1);
  const saved = page.waitForEvent("download");
  await page.getByRole("button", { name: "Export repo" }).click();
  const download = await saved;
  expect(download.suggestedFilename()).toBe("repo.hopper");
  expect(await readFile(await download.path(), "utf8")).toBe("a worksite");
  await expect(card(page)).toContainText("everything that was written in this worksite");
  await expect(card(page)).not.toContainText("Still open");
});

test("an export names the open Jobs and what stays behind before it is saved", async ({
  page,
  server,
}) => {
  server.workspace.addWorksite(REPO);
  server.workspace.addAgent(REPO, FOREMAN);
  server.workspace.addAgent(REPO, OPERATOR);
  let downloads = 0;
  page.on("download", () => {
    downloads += 1;
  });
  await page.goto("/#/settings/worksites");
  await page.addStyleTag({ content: WIDE_FONT });
  await page.getByRole("button", { name: "Export repo" }).click();
  await expect(card(page)).toContainText("Still open: kestrel.");
  await expect(card(page)).toContainText("What it did not push stays behind");
  await expectToFit(page, "the export");
  expect(downloads).toBe(0);
  const saved = page.waitForEvent("download");
  await page.getByRole("link", { name: "Save the file all the same" }).click();
  expect((await saved).suggestedFilename()).toBe("repo.hopper");
});

test("why an export did not work is shown under the worksite", async ({ page, server }) => {
  server.workspace.addWorksite(REPO);
  await page.route("**/api/v1/exports", (route) =>
    route.fulfill({
      status: 409,
      json: { error: "conflict", message: "this worksite is too large for one file" },
    }),
  );
  await page.goto("/#/settings/worksites");
  await page.getByRole("button", { name: "Export repo" }).click();
  await expect(card(page).getByRole("alert")).toHaveText("this worksite is too large for one file");
  await expect(page.getByRole("button", { name: "Export repo" })).toBeEnabled();
});

test("a worksite comes from another machine with its file and the folder of the clone", async ({
  page,
  server,
}) => {
  server.workspace.arrives.open_jobs = ["heron"];
  server.workspace.arrives.had_copies_folder = true;
  await open(page);
  await page.addStyleTag({ content: WIDE_FONT });
  await dialog(page).getByLabel(/^File/).setInputFiles(file());
  await expect(dialog(page)).toContainText("Shop, exported on 31 Dec 2026");
  await expect(dialog(page)).toContainText(
    "2 channels, 14 tickets, 2,300 posts, 9 notes, 1 routine",
  );
  await expect(dialog(page)).toContainText("These Jobs were open: heron.");
  await expect(dialog(page)).toContainText("Its folder for working copies stays there.");
  await expect(dialog(page).getByRole("checkbox")).toHaveCount(0);
  await expectToFit(page, "the import");
  expect(server.workspace.worksites).toHaveLength(0);

  await dialog(page)
    .getByLabel(/^Folder/)
    .fill("/work/shop");
  await dialog(page).getByRole("button", { name: "Import" }).click();
  await expect(dialog(page)).toHaveCount(0);
  expect(server.workspace.takenIn).toEqual([{ folder: "/work/shop", with_setup: false }]);
  // What came along is there without a reload.
  await expect(page.getByText("Came along").first()).toBeVisible();
});

for (const agrees of [false, true]) {
  test(`a set-up command is shown, and ${agrees ? "runs here once that is ticked" : "stays out by itself"}`, async ({
    page,
    server,
  }) => {
    server.workspace.arrives.setup = "pnpm install\nmake ready";
    await open(page);
    await dialog(page).getByLabel(/^File/).setInputFiles(file());
    const setup = dialog(page).getByRole("region", { name: "Set-up command" });
    await expect(setup).toContainText("pnpm install\nmake ready");
    const box = setup.getByRole("checkbox", { name: "Run it on this machine too" });
    await expect(box).not.toBeChecked();
    if (agrees) await box.check();
    await dialog(page)
      .getByLabel(/^Folder/)
      .fill("/work/shop");
    await dialog(page).getByRole("button", { name: "Import" }).click();
    await expect(dialog(page)).toHaveCount(0);
    expect(server.workspace.takenIn).toEqual([{ folder: "/work/shop", with_setup: agrees }]);
  });
}

test("a refusal is shown in its words, and another file or folder can be chosen", async ({
  page,
  server,
}) => {
  await open(page);
  await dialog(page).getByLabel(/^File/).setInputFiles(file("PK"));
  const alert = dialog(page).getByRole("alert");
  await expect(alert).toHaveText("this is not a worksite that Hopper exported");
  await dialog(page)
    .getByLabel(/^Folder/)
    .fill("/work/plain");
  await dialog(page).getByRole("button", { name: "Import" }).click();
  expect(server.calls.filter((call) => call.includes("/imports/"))).toEqual([]);

  await dialog(page).getByLabel(/^File/).setInputFiles(file());
  await expect(dialog(page)).toContainText("Shop, exported on");
  await expect(alert).toHaveCount(0);
  await dialog(page).getByRole("button", { name: "Import" }).click();
  await expect(alert).toHaveText("that is no git repository");
  await dialog(page)
    .getByLabel(/^Folder/)
    .fill("/work/shop");
  await dialog(page).getByRole("button", { name: "Import" }).click();
  await expect(dialog(page)).toHaveCount(0);
  expect(server.workspace.worksites.map(({ key }) => key)).toEqual(["/work/shop"]);
});

test("the same file can be chosen again when the server no longer has it", async ({
  page,
  server,
}) => {
  await open(page);
  const picker = dialog(page).getByLabel(/^File/);
  await picker.setInputFiles(file());
  await dialog(page)
    .getByLabel(/^Folder/)
    .fill("/work/shop");
  const gone = "that file is not here any more: choose it again";
  await page.route(
    "**/api/v1/imports/*",
    (route) => route.fulfill({ status: 404, json: { error: "not_found", message: gone } }),
    { times: 1 },
  );
  await dialog(page).getByRole("button", { name: "Import" }).click();
  await expect(dialog(page).getByRole("alert")).toHaveText(gone);
  // A browser says nothing when the file that a field holds is chosen again, and Playwright hides that. So the field
  // has to be empty.
  await expect(picker).toHaveValue("");
  await expect(dialog(page)).not.toContainText("exported on");
  await expect(dialog(page).getByLabel(/^Folder/)).toHaveValue("/work/shop");

  await picker.setInputFiles(file());
  await expect(dialog(page)).toContainText("Shop, exported on");
  await dialog(page).getByRole("button", { name: "Import" }).click();
  await expect(dialog(page)).toHaveCount(0);
  expect(server.workspace.takenIn).toEqual([{ folder: "/work/shop", with_setup: false }]);
});
