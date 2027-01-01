import { expect, test } from "./hopper";

test("settings are written to the file, and count without a restart", async ({ page, hopper }) => {
  await page.goto(await hopper.run("link"));
  await page.getByRole("link", { name: "Settings", exact: true }).click();
  const tab = (name: string) =>
    page.getByRole("navigation", { name: "Settings" }).getByRole("link", { name });
  const minutes = page.getByLabel("Minutes a check may take");
  // The server gives an engine 20 seconds to say its version, and as long again to list its models.
  await expect(
    page.getByRole("region", { name: "Engines here" }).getByRole("listitem"),
  ).toHaveCount(2, { timeout: 45_000 });
  await tab("Upkeep").click();
  await expect(minutes).toHaveValue("60");
  await minutes.fill("90");
  await page.getByRole("button", { name: "Save", exact: true }).click();
  await expect(page.getByText("Saved.")).toBeVisible();
  const { port } = new URL(hopper.url);
  // A first start has saved one engine for every role, and the page changed nothing else.
  const engine = expect.any(String);
  const engines = { foreman: engine, operator: engine, checker: engine };
  expect(await hopper.settings()).toEqual({ port: Number(port), check_minutes: 90, engines });

  // The second engine of this Hopper can be chosen. The first one is what a new Hopper has.
  await tab("Agents").click();
  const operator = page
    .getByRole("group", { name: "Jobs" })
    .getByRole("combobox", { name: "Engine", exact: true });
  await operator.selectOption({ index: 1 });
  const second = await operator.inputValue();
  expect(second).not.toBe("");
  await page.getByRole("button", { name: "Save", exact: true }).click();
  await expect(page.getByText("Saved.")).toBeVisible();
  expect(await hopper.settings()).toMatchObject({ engines: { operator: second } });

  await hopper.writeSettings({ port: Number(port), check_minutes: 45 });
  await tab("Upkeep").click();
  await page.reload();
  await expect(minutes).toHaveValue("45");
  // A name added here goes into the file and counts at once.
  await page.getByLabel("Another name").fill("job.example.net");
  await page.getByRole("button", { name: "Add" }).click();
  await expect(page.getByRole("button", { name: "Take away job.example.net" })).toBeVisible();
  expect(await hopper.settings()).toMatchObject({ hosts: ["job.example.net"] });
});
