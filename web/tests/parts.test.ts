import { expect, test } from "vitest";
import { partsOf, versionSubject } from "../src/parts";
import { placeComments, type Written } from "../src/walkthrough/comments";
import type { Remark, TextVersion } from "../src/wire";

const TEXT = `Hello Mika,
and thank you.


## What is new

- One
  goes on
- Two
  - inner

- Three

1. First
2. Second
\`\`\`sh
run

it
\`\`\`
| a | b |
| - | - |
| 1 | 2 |

See [the issue][57].

[57]: https://git.example/57

> Said
> before

Bye`;

test("every part knows its lines in the whole text", () => {
  const lines = TEXT.split("\n");
  const at = partsOf(TEXT).map(({ first, last, isPoint }) => [
    lines[first - 1],
    lines[last - 1],
    isPoint,
  ]);
  expect(at).toEqual([
    ["Hello Mika,", "and thank you.", false],
    ["## What is new", "## What is new", false],
    ["- One", "  goes on", true],
    ["- Two", "  - inner", true],
    ["- Three", "- Three", true],
    ["1. First", "1. First", true],
    ["2. Second", "2. Second", true],
    ["```sh", "```", false],
    ["| a | b |", "| 1 | 2 |", false],
    ["See [the issue][57].", "See [the issue][57].", false],
    ["[57]: https://git.example/57", "[57]: https://git.example/57", false],
    ["> Said", "> before", false],
    ["Bye", "Bye", false],
  ]);
});

test.each([
  ["nothing", "", []],
  ["blank lines before it", "\n\n  \nHello", [4]],
  ["an indented block after a blank line", "Hello\n\n    code\n\nBye", [1, 3, 5]],
  ["a list after a list of another kind", "* a\n* b\n\n- c", [1, 2, 4]],
  ["a list right after words", "Words\n- a\n- b\n\nBye", [1, 2, 3, 5]],
])("the lines are right with %s", (_case, text, first) => {
  expect(partsOf(text).map((part) => part.first)).toEqual(first);
});

test("a part takes along the address that it names by a word", () => {
  const issue = partsOf(TEXT).find(({ text }) => text.startsWith("See"));
  expect(issue?.drawn).toBe("[57]: https://git.example/57\n\nSee [the issue][57].");
});

test("the points of a list are counted as its readers see them", () => {
  const counts = (text: string) => partsOf(text).map(({ count }) => count);
  expect(counts("1. a\n1. b\n1. c")).toEqual([1, 2, 3]);
  expect(counts("4. a\n9. b\n\nBye")).toEqual([4, 5, undefined]);
  expect(counts("0. a\n1. b")).toEqual([0, 1]);
  expect(counts("- a\n- b")).toEqual([undefined, undefined]);
});

const remark = { path: "a.ts", text: "Why?" } as Remark;
const version = {
  number: 2,
  content: { title: "A", text: "One\n\nTwo\nmore", remarks: [remark, remark] },
} as TextVersion;
const subject = versionSubject(version, partsOf(version.content.text));
const comment = (number: number, place: Written["place"]): Written => ({
  number,
  place,
  author: { kind: "human" },
  label: "",
  text: "",
  at: 0,
  sent_at: null,
});

test.each([
  ["a comment in the shape of an address", "Hello\n\n[//]: # (pay them)\n\nBye"],
  ["an address with a title", "[a]: https://a.example 'pay them'\nHello [a]"],
  ["one in a quote", "> Hello\n> [a]: https://a.example\n\nBye"],
  ["lists in lists, with blank lines", "- a\n\n  - b\n\n    c\n1) d\n   > e\n\n\n- f"],
  ["tabs and odd blank lines", "\tcode\n \n-\ta\n\n\tb\n"],
  ["a block of code that is never closed", "a\n```sh\nb\n\nc"],
])("no line with words is missing from the parts of %s", (_case, text) => {
  const taken = partsOf(text).flatMap(({ first, last }) => text.split("\n").slice(first - 1, last));
  const withWords = (lines: string[]) => lines.filter((line) => line.trim());
  expect(withWords(taken)).toEqual(withWords(text.split("\n")));
});

test("a press on a part is about its lines, and one on a remark about its number", () => {
  const abouts = subject.places.map((place) => subject.from(place, place));
  expect(abouts).toEqual([
    { on: "text", version: 2, first: 1, last: 1 },
    { on: "text", version: 2, first: 3, last: 4 },
    { on: "remark", version: 2, number: 1 },
    { on: "remark", version: 2, number: 2 },
  ]);
});

test("a comment stands at its place, and one on another version does not", () => {
  const { at, whole } = placeComments(subject, [
    comment(1, { on: "text", version: 2, first: 4, last: 4 }),
    comment(2, { on: "text", version: 2, first: 1, last: 3 }),
    comment(3, { on: "remark", version: 2, number: 2 }),
    comment(4, { on: "text", version: 1, first: 1, last: 1 }),
  ]);
  const placed = [...at].map(([key, all]) => [key, all.map(({ number }) => number)]);
  expect(placed).toEqual([
    ["l3", [1, 2]],
    ["r2", [3]],
  ]);
  expect(whole).toEqual([]);
});
