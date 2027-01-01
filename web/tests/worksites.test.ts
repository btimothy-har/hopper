import { expect, test } from "vitest";
import { running } from "../src/views/Inactive";
import { worksitesOf } from "../src/views/WorksiteSettings";
import type { Agent, SettingsResponse } from "../src/wire";
import { named } from "../src/words";

const settings = {
  worksite_engines: {},
  worksite_models: {},
  copies: {},
  setup: { "/work/old": "make", "/work/unknown": "make" },
} as unknown as SettingsResponse;

test("an inactive worksite is not listed, also where the settings file names it", () => {
  const known = {
    worksites: [{ key: "/work/repo", label: "repo", former: [] }],
    inactive: [{ key: "/work/old", label: "old", former: [] }],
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

test("the names of those that stop read as a sentence, the Foreman first", () => {
  const foreman = { person: { kind: "foreman" } } as unknown as Agent;
  const job = (name: string) =>
    ({ person: { kind: "operator", job: { name } } }) as unknown as Agent;
  const [kestrel, merlin] = [job("kestrel"), job("merlin")];
  expect(named([foreman])).toBe("the Foreman");
  expect(named([kestrel])).toBe("kestrel");
  expect(named([kestrel, foreman])).toBe("the Foreman and kestrel");
  expect(named([kestrel, merlin, foreman])).toBe("the Foreman, kestrel and merlin");
});
