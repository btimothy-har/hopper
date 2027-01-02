import { describe, expect, test } from "vitest";
import { findPlace, linesOf, type Place, putLetters } from "../src/walkthrough/places";

const LOG = linesOf(
  ["$ tidy --dry-run", "would move a.txt", "Would move b.txt", "3", 'kept "c.txt"'].join("\n"),
);
const keys = (places: Place[], words: string) =>
  findPlace(places, words).places.map((one) => one.key);

describe("the place that words mean", () => {
  test.each([
    ["the whole line", "would move a.txt", ["l2"]],
    ["the whole line in other letters", "WOULD MOVE B.TXT", ["l3"]],
    ["a part of the line", "dry-run", ["l1"]],
    ["with other spaces and quotes", "kept  `c.txt`", ["l5"]],
    ["a number", "2", ["l2"]],
    ["a number with a word", "line 2", ["l2"]],
    ["a range", "lines 2-4", ["l2", "l3", "l4"]],
    ["a range that goes past the end", "4-90", ["l4", "l5"]],
    ["a number that stands there as a text", "3", ["l4"]],
    [
      "several lines that were copied out",
      "would move a.txt\nWould move b.txt\n3",
      ["l2", "l3", "l4"],
    ],
    ["words that do not stand there", "deleted", []],
    ["a number that is too high", "90", []],
    ["nothing", " ", []],
  ])("%s", (_case, words, expected) => {
    expect(keys(LOG, words)).toEqual(expected);
  });

  test("words that stand there twice mean the first, and say how often", () => {
    expect(findPlace(LOG, "move")).toMatchObject({ places: [{ key: "l2" }], times: 2 });
  });

  test("several lines end at the first that fits after their start", () => {
    const places = linesOf("}\nbegin\nmiddle\n}\n}");
    expect(keys(places, "begin\nmiddle\n}")).toEqual(["l2", "l3", "l4"]);
  });

  test("what else stands at a place counts when nothing is called that", () => {
    const rows = [
      { key: "r1", number: 1, text: "Monday", more: "Monday 12 late" },
      { key: "r2", number: 2, text: "late", more: "late 3" },
    ];
    expect(keys(rows, "late")).toEqual(["r2"]);
    expect(keys(rows, "12")).toEqual(["r1"]);
  });
});

test("letters stand at their places, several at one and one at several, and the rest are not found", () => {
  const { marks, found } = putLetters(LOG, { A: "dry-run", B: "1-2", C: "deleted" });
  expect([...marks]).toEqual([
    ["l1", ["A", "B"]],
    ["l2", ["B"]],
  ]);
  expect([...found]).toEqual(["A", "B"]);
});
