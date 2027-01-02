import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { folderNow, routeNow, takeAlong } from "../src/former";
import { hrefTo, type KnownRoute, parseRoute } from "../src/route";

const known = {
  worksites: [
    { key: "/new/repo", label: "repo", former: ["/old/repo", "/older"] },
    { key: "/old/repo/sub", label: "sub", former: [] },
  ],
  inactive: [{ key: "/new/idle", label: "idle", former: ["/old/idle"] }],
};
const inAddress = encodeURIComponent;

test("a folder leads to the worksite that had it, and one that is a worksite to itself", () => {
  expect(folderNow(known, "/older")).toBe("/new/repo");
  expect(folderNow(known, "/old/idle")).toBe("/new/idle");
  expect(folderNow(known, "/old/repo/sub")).toBe("/old/repo/sub");
  expect(folderNow(known, "/elsewhere")).toBe("/elsewhere");
  const taken = { key: "/older", label: "another", former: [] };
  expect(folderNow({ ...known, worksites: [...known.worksites, taken] }, "/older")).toBe("/older");
});

test.each([
  "#/tickets/7?worksite=W",
  "#/tickets/7?worksite=W&alone=1",
  "#/board?worksite=W&label=bug&under=3&closed=1",
  "#/file?worksite=W",
  "#/outbox/7?worksite=W",
  "#/channels/4?outbox=7%3AW",
  "#/channels/4?ticket=7&worksite=W&agents=list",
])("an old address opens the same page under the folder of now: %s", (address) => {
  const old = parseRoute(address.replace("W", inAddress("/old/repo")));
  const now = routeNow(known, old);
  expect(now).toEqual(parseRoute(address.replace("W", inAddress("/new/repo"))));
  expect(hrefTo(now as KnownRoute)).not.toContain("old");
  expect(routeNow(known, now)).toBe(now);
});

test.each(["#/board", "#/channels/4", "#/agents/ag_1", "#/settings", "#/nowhere"])(
  "an address without a worksite stays as it is: %s",
  (address) => {
    const route = parseRoute(address);
    expect(routeNow(known, route)).toBe(route);
  },
);

let stored: Map<string, string>;
beforeEach(() => {
  stored = new Map();
  vi.stubGlobal("localStorage", {
    get length() {
      return stored.size;
    },
    key: (at: number) => [...stored.keys()][at] ?? null,
    getItem: (key: string) => stored.get(key) ?? null,
    setItem: (key: string, value: string) => stored.set(key, value),
    removeItem: (key: string) => stored.delete(key),
  });
});
afterEach(() => vi.unstubAllGlobals());

test("what this browser remembers of a worksite comes along, and nothing else is touched", () => {
  const others = {
    "hopper:folded:/old/repo/sub": "1",
    "hopper:draft:act:/old/repo/sub:7": "sub",
    "hopper:draft:conversation:1": "post",
  };
  stored = new Map([
    ["hopper:folded:/old/repo", "1"],
    ["hopper:draft:act:/old/repo:7", "act"],
    ["hopper:draft:assign:/older:8", "assign"],
    ["hopper:folded:/old/idle", "1"],
    ...Object.entries(others),
  ]);
  takeAlong(known);
  expect(Object.fromEntries(stored)).toEqual({
    "hopper:folded:/new/repo": "1",
    "hopper:draft:act:/new/repo:7": "act",
    "hopper:draft:assign:/new/repo:8": "assign",
    "hopper:folded:/new/idle": "1",
    ...others,
  });
});

test("what was written since the change is not replaced by an older draft", () => {
  stored.set("hopper:draft:act:/old/repo:7", "older").set("hopper:draft:act:/new/repo:7", "newer");
  takeAlong(known);
  expect([...stored]).toEqual([["hopper:draft:act:/new/repo:7", "newer"]]);
});

test("a browser that refuses storage opens the app all the same", () => {
  vi.stubGlobal("localStorage", undefined);
  expect(() => takeAlong(known)).not.toThrow();
});
