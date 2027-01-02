import { expect, test } from "vitest";
import { type CodeLine, changedParts, keyed, shownCode } from "../src/walkthrough/code";

/** Twenty lines, of which line 10 took the place of another. */
const FILE = keyed(
  Array.from({ length: 20 }, (_, index) => index + 1).flatMap((number): CodeLine[] =>
    number === 10
      ? [
          { sign: "-", number, text: "was ten" },
          { sign: "+", number, text: "is ten" },
        ]
      : [{ sign: " ", number, text: `line ${number}.` }],
  ),
);
const keys = (parts: ReturnType<typeof changedParts>) =>
  parts.map((part) => `${part[0]?.key}-${part.at(-1)?.key}`);
const shown = (asked: string | undefined, points = {}) =>
  keys(shownCode(FILE, asked, points).parts);

test("a change is shown with three lines around it, and a file without one is shown whole", () => {
  expect(keys(changedParts(FILE))).toEqual(["n7-n13"]);
  expect(keys(changedParts(FILE.filter(({ sign }) => sign === " ")))).toEqual(["n1-n20"]);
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
