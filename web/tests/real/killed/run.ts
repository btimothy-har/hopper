import { rename, writeFile } from "node:fs/promises";
import { join } from "node:path";
import type { AgentsResponse } from "../../../src/wire";
import { addWorksite, ask, expect, test, write } from "../hopper";

test.use({ agents: "in a core" });

test("an agent runs until the run is killed", async ({ page, hopper }) => {
  await addWorksite(page, hopper, await hopper.repository());
  await write(page, "Is anybody there?");
  const state = async () => (await ask<AgentsResponse>(page, "agents")).agents[0]?.state;
  await expect.poll(state, { timeout: 30_000 }).toMatch(/idle|done/);
  const folder = process.env.HOPPER_TEST_FOLDER ?? "";
  await writeFile(join(folder, "written"), JSON.stringify(await hopper.own()));
  await rename(join(folder, "written"), join(folder, "started"));
  await new Promise(() => {});
});
