import { expect, test, vi } from "vitest";
import { ApiError, createApi, createRequest, queries, withQuery } from "../src/data/api";
import { changes, posts, refused, ticketDetail } from "./wire/examples";

const answering = (body: BodyInit | null, init: ResponseInit) => {
  const signedOut = vi.fn();
  const fetch = vi.fn(async (_path: string, _init?: RequestInit) => new Response(body, init));
  return { request: createRequest(fetch, signedOut), fetch, signedOut };
};

test("a worksite goes in the query, encoded", () => {
  expect(queries.ticket("/work/a b&c", 4).path).toBe(
    "/api/v1/tickets/4?worksite=%2Fwork%2Fa+b%26c",
  );
  expect(withQuery("/x", { worksite: null, label: undefined })).toBe("/x");
});

test("a refusal comes with the server's own words", async () => {
  const { request, signedOut } = answering(JSON.stringify(refused), { status: 409 });
  await expect(request("GET", "/x")).rejects.toEqual(new ApiError("conflict", refused.message));
  expect(signedOut).not.toHaveBeenCalled();
});

test("an ended sign-in is told apart from every other refusal", async () => {
  const body = JSON.stringify({ error: "unauthorized", message: "sign in first" });
  const { request, signedOut } = answering(body, { status: 401 });
  await expect(request("GET", "/x")).rejects.toMatchObject({ kind: "unauthorized" });
  expect(signedOut).toHaveBeenCalledOnce();
});

test.each([
  ["<html>bad gateway</html>", 502],
  ['{"tickets": [', 200],
])("an answer that is not Hopper's counts as no answer: %s", async (body, status) => {
  await expect(answering(body, { status }).request("GET", "/x")).rejects.toMatchObject({
    kind: "unreachable",
  });
});

test("a write sends JSON, and one without a body says nothing about it", async () => {
  const { request, fetch } = answering(null, { status: 204 });
  const api = createApi(request);
  await api.markRead(9, 21);
  await api.withdraw("/work/repo", 4);
  expect(fetch.mock.calls).toEqual([
    [
      "/api/v1/conversations/9/read",
      {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: '{"through":21}',
      },
    ],
    ["/api/v1/tickets/4/withdraw?worksite=%2Fwork%2Frepo", { method: "POST" }],
  ]);
});

test("each change is read again by the answers it can alter", () => {
  const touching = <T>(
    query: { touchedBy: (c: (typeof changes)[number], held: T) => boolean },
    held: T,
  ) => changes.filter((change) => query.touchedBy(change, held)).map((change) => change.id);
  // The posts in the examples are those of ticket 4, conversation 9.
  expect(touching(queries.posts(9), { ...posts, posts: [] })).toEqual([41, 42, 43, 44, 45, 50, 53]);
  // In the examples, 49 is a post in channel 1 and 56 its new summary.
  expect(touching(queries.summary(1), { summary: null })).toEqual([49, 56]);
  expect(touching(queries.posts(1), { ...posts, posts: [] })).not.toContain(56);
  expect(touching(queries.ticket("/work/repo", 7), ticketDetail)).toEqual([41, 42, 43, 44, 45]);
  expect(touching(queries.ticket("/work/other", 7), ticketDetail)).toEqual([]);
  const agents = changes.filter((one) => one.type === "agent_changed").map((one) => one.id);
  expect(agents.length).toBeGreaterThan(0);
  const tickets = touching(queries.ticket("/work/repo", 7), ticketDetail);
  const all = touching(queries.agents({ worksite: null }), { agents: [] });
  // One from another machine brings its tickets, agents and conversations along, and says no more than this. So does
  // one that is made inactive or active.
  const comes = changes
    .filter((one) => one.type === "worksite_added" || one.type === "worksite_changed")
    .map((one) => one.id);
  expect(comes).toHaveLength(2);
  expect(all).toEqual([...tickets, ...agents, ...comes].sort());
  expect(touching(queries.tickets({ worksite: null }), { tickets: [], more: false })).toEqual([
    ...tickets,
    ...comes,
  ]);
  expect(touching(queries.conversations(), { conversations: [] })).toEqual(
    expect.arrayContaining(comes),
  );
  expect(touching(queries.agents({ worksite: "/work/other" }), { agents: [] })).toEqual([]);
  expect(touching(queries.worksites(), { worksites: [], inactive: [] })).toEqual([47, 48]);
});
