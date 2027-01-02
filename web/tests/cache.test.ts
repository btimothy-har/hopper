import { expect, test } from "vitest";
import type { Query } from "../src/data/api";
import { Cache } from "../src/data/cache";
import type { Change } from "../src/wire";

const change = { id: 1, at: 0, worksite: "/a", type: "ticket_filed", number: 1 } satisfies Change;
const tickets: Query<string> = { path: "/t", touchedBy: (c) => c.type === "ticket_filed" };
const settle = () => new Promise((resolve) => setTimeout(resolve));

/** A server whose answers the test gives one by one. */
function server() {
  const asked: { answer: (data: string) => void; fail: () => void }[] = [];
  const cache = new Cache(
    () =>
      new Promise((resolve, reject) => {
        asked.push({ answer: resolve, fail: () => reject(new Error("no answer")) });
      }),
  );
  return { asked, cache };
}

test("two who look at the same thing cause one read", async () => {
  const { asked, cache } = server();
  let drawn = 0;
  cache.watch(tickets, () => drawn++);
  cache.watch(tickets, () => drawn++);
  asked[0]?.answer("one");
  await settle();
  expect([asked.length, drawn, cache.held(tickets).data]).toEqual([1, 2, "one"]);
});

test("a change during a read makes it read again, once for any number of changes", async () => {
  const { asked, cache } = server();
  cache.watch(tickets, () => {});
  cache.changed(change);
  cache.changed(change);
  expect(asked).toHaveLength(1);
  asked[0]?.answer("old");
  await settle();
  expect(asked).toHaveLength(2);
  asked[1]?.answer("new");
  await settle();
  expect([asked.length, cache.held(tickets).data]).toEqual([2, "new"]);
});

test("a change that concerns something else reads nothing", async () => {
  const { asked, cache } = server();
  cache.watch(tickets, () => {});
  asked[0]?.answer("one");
  await settle();
  cache.changed({ id: 2, at: 0, worksite: "/a", type: "worksite_added" });
  expect(asked).toHaveLength(1);
});

test("what nobody looks at is forgotten when it changes, and read afresh later", async () => {
  const { asked, cache } = server();
  const leave = cache.watch(tickets, () => {});
  asked[0]?.answer("one");
  await settle();
  leave();
  expect(cache.held(tickets).data).toBe("one");
  cache.changed(change);
  expect([asked.length, cache.held(tickets).data]).toEqual([1, undefined]);
  cache.watch(tickets, () => {});
  expect(asked).toHaveLength(2);
});

test("a failed read keeps the last good answer, and a reset tries again", async () => {
  const { asked, cache } = server();
  cache.watch(tickets, () => {});
  asked[0]?.answer("one");
  await settle();
  cache.reset();
  asked[1]?.fail();
  await settle();
  expect(cache.held(tickets)).toMatchObject({ data: "one", error: { message: "no answer" } });
  cache.reset();
  asked[2]?.answer("two");
  await settle();
  expect(cache.held(tickets)).toEqual({ data: "two", error: null });
});

test("what a write answered with is shown, and an older answer on its way is read again", async () => {
  const { asked, cache } = server();
  let drawn = 0;
  cache.watch(tickets, () => {
    drawn += 1;
  });
  cache.put(tickets, "written");
  expect([drawn, cache.held(tickets).data]).toEqual([1, "written"]);
  asked[0]?.answer("before");
  await settle();
  asked[1]?.answer("written");
  await settle();
  expect([asked.length, cache.held(tickets).data]).toEqual([2, "written"]);
});

test("what no change tells of is read again when somebody opens it, also while an answer is on its way", async () => {
  const { asked, cache } = server();
  const folder: Query<string> = { path: "/f", touchedBy: () => false, readWhenOpened: true };
  const leave = cache.watch(folder, () => {});
  leave();
  const leaveAgain = cache.watch(folder, () => {});
  cache.watch(folder, () => {})();
  asked[0]?.answer("before");
  await settle();
  asked[1]?.answer("now");
  await settle();
  expect([asked.length, cache.held(folder).data]).toEqual([2, "now"]);

  leaveAgain();
  cache.watch(folder, () => {});
  // The last answer stays until the next one is here.
  expect([asked.length, cache.held(folder).data]).toEqual([3, "now"]);
});
