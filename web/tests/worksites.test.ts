import { expect, test } from "vitest";
import { running } from "../src/views/Inactive";
import { worksitesOf } from "../src/views/WorksiteSettings";
import type { Agent, SettingsResponse } from "../src/wire";

const settings = {
  worksite_engines: {},
  worksite_models: {},
  copies: {},
  setup: { "/work/old": "make", "/work/unknown": "make" },
} as unknown as SettingsResponse;

test("an inactive worksite is not listed, also where the settings file names it", () => {
  const known = {
    worksites: [{ key: "/work/repo", label: "repo" }],
    inactive: [{ key: "/work/old", label: "old" }],
  };
  expect(worksitesOf(settings, known).map(({ key }) => key)).toEqual([
    "/work/repo",
    "/work/unknown",
  ]);
});

test("the dialog names those whose program runs or is about to", () => {
  const states = ["idle", "working", "starting", "stopped", "ended", "closed"];
  const agents = states.map((state) => ({ state }) as unknown as Agent);
  expect(running(agents).map(({ state }) => state)).toEqual(["idle", "working", "starting"]);
});
