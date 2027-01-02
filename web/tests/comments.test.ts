import { expect, test } from "vitest";
import { linesIn, shownCode } from "../src/walkthrough/code";
import {
  between,
  fileSubject,
  placeComments,
  placesOf,
  readThrough,
  thingSubject,
} from "../src/walkthrough/comments";
import { linesOf, type Place } from "../src/walkthrough/places";
import type { Place as About, Comment, FileChange } from "../src/wire";

const WHERE = { stop: 1, thing: 2 };
const comment = (number: number, place: About, by: "human" | "program" = "human"): Comment => ({
  number,
  place,
  author: { kind: by },
  label: "",
  text: "",
  at: 0,
  sent_at: 1,
});
const numbers = (all: Pick<Comment, "number">[] | undefined) => all?.map(({ number }) => number);

const text = thingSubject(WHERE, 1, { kind: "text", name: "Log" }, linesOf("a\nsame\n\nsame\nb"));
const at = (subject: typeof text, key: string) =>
  subject.places.find((place) => place.key === key) as Place;

test("a line that stands there twice is found by its number", () => {
  const fourth = text.from(at(text, "l4"), at(text, "l4"));
  expect(placesOf(text, fourth).map(({ key }) => key)).toEqual(["l4"]);
});

test("places are taken in their order, whichever was pressed first", () => {
  const keys = between(text, at(text, "l4"), at(text, "l2")).map(({ key }) => key);
  expect(keys).toEqual(["l2", "l3", "l4"]);
});

test("a box of a diagram is kept by its words alone, cut where the server takes no more", () => {
  const long = `${"😀".repeat(600)}`;
  const places = [
    { key: "d1", text: "Load" },
    { key: "d2", text: long },
    { key: "d3", text: " " },
  ];
  const diagram = thingSubject(WHERE, 1, { kind: "diagram", name: "Way" }, places);
  expect(diagram.places.map(({ key }) => key)).toEqual(["d1", "d2"]);
  const about = diagram.from(places[1] as Place, places[1] as Place);
  const spot = { words: "😀".repeat(500), number: null };
  expect(about).toEqual({
    on: "thing",
    stop: 1,
    thing: 2,
    version: 1,
    at: { first: spot, last: spot },
  });
  expect(placesOf(diagram, about).map(({ key }) => key)).toEqual(["d2"]);
});

test("a comment whose place is gone stands at the whole thing", () => {
  const spot = { words: "x", number: 99 };
  const lost = { on: "thing", ...WHERE, version: 1, at: { first: spot, last: spot } } as const;
  const other = { on: "thing", ...WHERE, version: 2, at: null } as const;
  const placed = placeComments(text, [comment(1, lost), comment(2, other)]);
  expect(numbers(placed.whole)).toEqual([1]);
});

const FILE: FileChange = {
  path: "a.ts",
  was: null,
  kind: "changed",
  added: 1,
  removed: 1,
  cut: null,
  parts: [
    {
      now: 1,
      before: 1,
      lines: [" a", "-b", "+c", ...Array.from({ length: 28 }, (_, index) => ` line ${index + 3}`)],
    },
  ],
};
const line = (number: number, side: "now" | "before" = "now") => ({ side, number });
const onLines = (stop: number | null, first: number): About => ({
  on: "file",
  path: "a.ts",
  stop,
  at: { first: line(first), last: line(first) },
});

test("a removed line and the new one of the same number are two places", () => {
  const file = fileSubject(null, "a.ts", linesIn(FILE));
  const at = { first: line(2, "before"), last: line(2) };
  const about: About = { on: "file", path: "a.ts", stop: null, at };
  expect(placesOf(file, about).map(({ key }) => key)).toEqual(["o2", "n2"]);
});

test("a comment on lines that a stop does not show is left to where it was written", () => {
  const here = fileSubject({ stop: 1, thing: 1, version: 1 }, "a.ts", linesIn(FILE));
  const all = [comment(1, onLines(2, 20)), comment(2, onLines(1, 20))];
  const placed = placeComments(here, [...all, comment(3, onLines(2, 1))], (key) => key === "n1");
  expect(numbers(placed.whole)).toEqual([2]);
  expect(numbers(placed.at.get("n1"))).toEqual([3]);
});

test("the diff also shows lines that only a comment is about", () => {
  const { parts } = shownCode(linesIn(FILE), null, {}, [["n20", "n21"], ["n1"]]);
  expect(parts.map((part) => part.map(({ key }) => key))).toEqual([
    ["n1", "o2", "n2", "n3", "n4", "n5"],
    ["n20", "n21"],
  ]);
});

test.each([
  ["nothing new was seen", [], 2],
  ["the first new one was seen", [3], 3],
  ["only a later one was seen", [6], 2],
  ["all were seen", [3, 6], 6],
])("how far was read when %s", (_case, seen, through) => {
  const stop = { on: "stop", stop: 1 } as const;
  const all = [
    comment(2, stop, "program"),
    comment(3, stop, "program"),
    comment(4, stop),
    comment(6, stop, "program"),
  ];
  expect(readThrough(all, 2, new Set(seen))).toBe(through);
});
