import { expect, test } from "vitest";
import { linesOf, linkIn } from "../src/outbox";
import { agoWords } from "../src/words";

test.each([
  ["an address alone", "https://git.example/a/1#c-2\n", "https://git.example/a/1#c-2"],
  [
    "the last of several",
    "See https://a.example/old\nhttps://b.example/new",
    "https://b.example/new",
  ],
  ["one in a sentence", "Done (https://a.example/1).", "https://a.example/1"],
  ["one that is none after one that is", "https://a.example/1 http://[", "https://a.example/1"],
])("the link in what a command printed is %s", (_case, said, href) => {
  expect(linkIn(said)?.href).toBe(href);
});

test.each(["", "Sent.", "ftp://a.example", "javascript:alert(1)"])(
  "there is no link in %j",
  (said) => {
    expect(linkIn(said)).toBeNull();
  },
);

test.each([
  ["now", [null, 28, 29]],
  ["before", [28, null, 29]],
] as const)("lines of a change are numbered on the side of the remark: %s", (side, numbers) => {
  const code = ["-if (few)", "+if (left < 5)", "   show()"];
  expect(linesOf({ code, side, first: 28 }).map(({ number }) => number)).toEqual(numbers);
});

test.each([
  [20, "now"],
  [4 * 60, "4 min"],
  [59.6 * 60, "1 h"],
  [47 * 3600, "47 h"],
  [72 * 3600, "3 d"],
])("something from %d seconds ago is as old as %s", (seconds, words) => {
  const now = Date.UTC(2027, 0, 2);
  expect(agoWords(now - seconds * 1000, now)).toBe(words);
});
