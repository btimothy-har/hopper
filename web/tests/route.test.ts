import { expect, test } from "vitest";
import { BOARD, hrefTo, type KnownRoute, parseRoute } from "../src/route";

test.each<KnownRoute>([
  { view: "channels", conversation: null },
  { view: "channels", conversation: 12 },
  BOARD,
  {
    view: "board",
    worksite: "/work/a b&c",
    labels: ["web", "bug"],
    under: 4,

    closed: true,
  },
  { view: "ticket", worksite: "/work/ré#po?", number: 4 },
  { view: "ticket", worksite: "/work/a b&c", number: 4, alone: true },
  { view: "walkthrough", worksite: "/work/a b&c", number: 12 },
  { view: "walkthrough", worksite: "/work/a b&c", number: 12, stop: 3 },
  { view: "walkthrough", worksite: "/work/a b&c", number: 12, stop: "diff" },
  { view: "outbox", worksite: "/work/a b&c", number: 12 },
  { view: "walkthroughs" },
  { view: "file", worksite: null },
  { view: "file", worksite: "/work/repo" },
  { view: "agents", agent: null },
  { view: "agents", agent: "ag_1" },
  { view: "channels", conversation: 12, ticket: { worksite: "/work/a b&c", number: 4 } },
  { view: "settings" },
  { view: "settings", tab: "agents" },
  { view: "settings", tab: "upkeep" },
  { view: "channels", conversation: 12, agents: "list" },
  { view: "channels", conversation: 12, agents: "ag_1" },
  { ...BOARD, worksite: "/work/repo", agents: "ag_1" },
  { ...BOARD, worksite: "/work/repo", outbox: "list" },
  { ...BOARD, outbox: { worksite: "/work/a b&c:d", number: 4 } },
  { view: "channels", conversation: 12, outbox: { worksite: "/work/ré#po?", number: 4 } },
])("an address leads back to its view: %o", (route) => {
  expect(parseRoute(hrefTo(route))).toEqual(route);
});

test("the bare address opens the board", () => {
  expect(parseRoute("")).toEqual(BOARD);
  expect(parseRoute("#/")).toEqual(BOARD);
});

test.each(["4", "0:/work/repo", "4:", "nothing"])(
  "the board opens without an outbox that is none: %s",
  (outbox) => {
    expect(parseRoute(`#/board?outbox=${encodeURIComponent(outbox)}`)).toEqual(BOARD);
  },
);

test.each([
  "#/nowhere",
  "#/board/1",
  "#/channels/0",
  "#/channels/1e3",
  "#/channels/1/2",
  "#/tickets/4",
  "#/agents/1",
  "#/outbox",
  "#/outbox/4",
  "#/outbox/0?worksite=%2Fa",
  "#/walkthroughs/12",
  "#/walkthroughs/12/0?worksite=%2Fa",
  "#/walkthroughs/12/all?worksite=%2Fa",
  "#/walkthroughs/12/3/4?worksite=%2Fa",
  "#/settings/nowhere",
  "#/settings/agents/1",
  "#/plans",
  "#/plans/6",
  "#/tickets?worksite=%2Fa",
])("%s is no address", (hash) => {
  expect(parseRoute(hash)).toEqual({ view: "unknown" });
});
