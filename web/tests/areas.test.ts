import { expect, test } from "vitest";
import { AREAS, type Chosen, giveUp, isApart, lookUp, NOBODY, NOTHING } from "../src/views/areas";

const SITE = "/work/repo";
const only = (model: string | null, effort: string | null = null) => ({ model, effort });
const set: Chosen = {
  engines: { ...NOBODY, operator: "two" },
  models: {
    one: { ...NOTHING, foreman: only("chief", "some"), job_default: only("m", "much") },
  },
  worksite_engines: {},
  worksite_models: { [SITE]: { one: { ...NOTHING, foreman: only("boss"), subagents: only("s") } } },
};

// The same as `a_blank_model_falls_back_by_itself` in the server.
test("a level takes what Default has, and a summary takes what the Foreman has", () => {
  expect(lookUp(set, SITE, "one", "job_low")).toEqual(only("m", "much"));
  // What is set for a level counts before what a worksite says about the default one.
  const levels: Chosen = {
    ...set,
    models: { one: { ...NOTHING, job_high: only("big"), job_default: only("m", "much") } },
    worksite_models: { [SITE]: { one: { ...NOTHING, job_default: only("here") } } },
  };
  expect(lookUp(levels, SITE, "one", "job_high")).toEqual(only("big", "much"));
  expect(lookUp(levels, SITE, "one", "job_low")).toEqual(only("here", "much"));
  expect(lookUp(set, null, "one", "summary")).toEqual(only("chief", "some"));
  expect(lookUp(set, SITE, "one", "summary")).toEqual(only("boss", "some"));
  expect(lookUp(set, SITE, "two", "summary")).toEqual(only(null));
});

test("a worksite that gives up an area keeps what it has in the others", () => {
  const [foreman, jobs] = AREAS.filter(({ name }) => name !== "checker");
  if (!foreman || !jobs) throw new Error("no areas");
  expect(isApart(set, SITE, foreman, "one")).toBe(true);
  expect(isApart(set, SITE, jobs, "one")).toBe(false);
  // An engine of its own counts only where it is not the one that is set for all.
  const engines = (operator: string): Chosen => ({
    ...set,
    worksite_engines: { [SITE]: { ...NOBODY, operator } },
  });
  expect(isApart(engines("two"), SITE, jobs, "one")).toBe(false);
  expect(isApart(engines("one"), SITE, jobs, "one")).toBe(true);
  // On one engine the subagents stand with the Jobs.
  const shared = { ...set, engines: NOBODY };
  expect(isApart(shared, SITE, jobs, "one")).toBe(true);
  const left = giveUp(shared, SITE, foreman, "one");
  expect(left.worksite_models[SITE]?.one).toEqual({ ...NOTHING, subagents: only("s") });
  expect(isApart(left, SITE, foreman, "one")).toBe(false);
});

test("giving up its models leaves a worksite its engines", () => {
  const [foreman] = AREAS;
  if (!foreman) throw new Error("no areas");
  const own = { [SITE]: { ...NOBODY, foreman: "two" } };
  expect(giveUp({ ...set, worksite_engines: own }, SITE, foreman, "one").worksite_engines).toEqual(
    own,
  );
});

test("giving up an area keeps the subagents of another one on another engine", () => {
  const [foreman, jobs] = AREAS.filter(({ name }) => name !== "checker");
  if (!foreman || !jobs) throw new Error("no areas");
  const own = { ...NOTHING, subagents: only("s") };
  const apart: Chosen = {
    ...set,
    worksite_engines: { [SITE]: { ...NOBODY, foreman: "two", operator: "one" } },
    worksite_models: { [SITE]: { one: own, two: own, three: own } },
  };
  const left = (area: typeof jobs) => {
    const models = giveUp(apart, SITE, area, "one").worksite_models[SITE] ?? {};
    return Object.keys(models).filter((engine) => models[engine]?.subagents.model);
  };
  expect(left(foreman)).toEqual(["one"]);
  expect(left(jobs)).toEqual(["two"]);
});
