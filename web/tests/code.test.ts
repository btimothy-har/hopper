import { expect, test } from "vitest";
import { changedParts, linesIn, shownCode } from "../src/walkthrough/code";
import type { FileChange } from "../src/wire";

const plain = (from: number, until: number) =>
  Array.from({ length: until - from + 1 }, (_, index) => ` line ${from + index}.`);
const fileOf = (...parts: FileChange["parts"]): FileChange => ({
  path: "a.py",
  was: null,
  kind: "changed",
  added: 1,
  removed: 1,
  cut: null,
  parts,
});

/** Twenty lines, of which line 10 took the place of another. */
const FILE = linesIn(
  fileOf({
    now: 1,
    before: 1,
    lines: [...plain(1, 9), "-was ten", "+is ten", ...plain(11, 20)],
  }),
);
const keys = (parts: ReturnType<typeof changedParts>) =>
  parts.map((part) => `${part[0]?.key}-${part.at(-1)?.key}`);
const shown = (asked: string | undefined, points = {}) =>
  keys(shownCode(FILE, asked, points).parts);

test("a change is shown with three lines around it, and a file without one is shown whole", () => {
  expect(keys(changedParts(FILE))).toEqual(["n7-n13"]);
  expect(keys(changedParts(FILE.filter(({ sign }) => sign === " ")))).toEqual(["n1-n20"]);
});

test("a change in the first lines of a file shows no more than what is around it", () => {
  const file = linesIn(fileOf({ now: 1, before: 1, lines: ["+one", ...plain(2, 20)] }));
  expect(keys(changedParts(file))).toEqual(["n1-n4"]);
});

test.each([
  ["one range", "3-5", ["n3-n5"]],
  ["two", "3-5, 12", ["n3-n5", "n12-n12"]],
  ["one that starts where a line was removed", "10-12", ["o10-n12"]],
  ["one past the end", "19-90", ["n19-n20"]],
  ["none that is there", "90-95", ["n7-n13"]],
  ["no numbers", "all of it", ["n7-n13"]],
])("what is shown when an agent asks for %s", (_case, asked, expected) => {
  expect(shown(asked)).toEqual(expected);
});

test("a letter far from what was asked for brings its lines along", () => {
  expect(shown("3-5", { A: "line 4." })).toEqual(["n3-n5"]);
  expect(shown("3-5", { A: "line 17." })).toEqual(["n3-n5", "n15-n19"]);
});

test("a letter means a line that is there, and a removed one only by its words", () => {
  const { letters } = shownCode(FILE, undefined, { A: "10", B: "was ten", C: "is gone" });
  const places = [...letters].map(([letter, found]) => [
    letter,
    found.places.map((one) => one.key),
  ]);
  expect(places).toEqual([
    ["A", ["n10"]],
    ["B", ["o10"]],
    ["C", []],
  ]);
});

test("a file that was cut is shown in the parts that are there", () => {
  const cut = linesIn(
    fileOf(
      { now: 8, before: 8, lines: [" line 8.", "+nine"] },
      { now: 40, before: 39, lines: ["-was", " line 40."] },
    ),
  );
  expect(keys(shownCode(cut, null, {}).parts)).toEqual(["n8-n9", "o39-n40"]);
  expect(keys(shownCode(cut, "1-90", {}).parts)).toEqual(["n8-n9", "o39-n40"]);
});
