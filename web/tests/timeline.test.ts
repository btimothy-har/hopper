import { expect, test } from "vitest";
import { lines, type Timeline, withNewest, withOlder } from "../src/timeline";
import type { Person, Post, PostsResponse } from "../src/wire";
import { posts as example } from "./wire/examples";

const HUMAN: Person = { kind: "human" };
const AGENT: Person = { kind: "foreman", agent_id: "ag_1", floor_id: "fl_1" };
const NOON = new Date(2030, 0, 2, 12).getTime();
const MINUTE = 60_000;

const post = (id: number, more: Partial<Post> = {}): Post => ({
  id,
  number: id,
  author: HUMAN,
  at: NOON,
  text: `${id}`,
  change: null,
  receipts: [],
  attachments: [],
  ...more,
});
const page = (ids: number[], older: boolean): PostsResponse => ({
  ...example,
  posts: ids.map((id) => post(id)),
  older,
});
const ids = (timeline: Timeline) => [timeline.posts.map((one) => one.id), timeline.older];

test("a newer page keeps the older posts that were asked for", () => {
  let held = withNewest(null, page([4, 5, 6], true));
  held = withOlder(held, 4, page([1, 2, 3], false));
  expect(ids(held)).toEqual([[1, 2, 3, 4, 5, 6], false]);
  held = withNewest(held, page([6, 7, 8], true));
  expect(ids(held)).toEqual([[1, 2, 3, 4, 5, 6, 7, 8], false]);
});

test("when more was written than a page holds, the timeline starts afresh instead of hiding a gap", () => {
  const held = withNewest(withNewest(null, page([1, 2, 3], false)), page([7, 8, 9], true));
  expect(ids(held)).toEqual([[7, 8, 9], true]);
  // An older page that was on its way belongs to the timeline from before.
  expect(withOlder(held, 1, page([0], false))).toBe(held);
});

test("an empty conversation fills up", () => {
  const held = withNewest(null, page([], false));
  expect(ids(withNewest(held, page([3], false)))).toEqual([[3], false]);
});

test("the line for new posts stands before the first unread one by somebody else", () => {
  const all = [post(1), post(2), post(3, { author: AGENT }), post(4, { author: AGENT })];
  const starting = (read: number) =>
    lines(all, read)
      .filter((line) => line.startsNew)
      .map((line) => line.post.id);
  expect([starting(0), starting(3), starting(4)]).toEqual([[3], [4], []]);
});

test("posts stand under one name only when they follow closely and nothing comes between", () => {
  const joins = (before: Partial<Post>, after: Partial<Post>) =>
    lines([post(1, before), post(2, after)], 9)[1]?.joins;
  expect(joins({}, { at: NOON + MINUTE })).toBe(true);
  expect(joins({}, { at: NOON + 6 * MINUTE })).toBe(false);
  expect(joins({}, { author: AGENT })).toBe(false);
  expect(joins({ change: "claim" }, {})).toBe(false);
  expect(joins({ at: NOON - 12 * 60 * MINUTE - 1 }, { at: NOON - 12 * 60 * MINUTE })).toBe(false);
});
