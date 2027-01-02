import { expect, test } from "vitest";
import {
  alike,
  comparedWith,
  goingOnFrom,
  othersChanged,
  partsChanged,
  type Row,
  remarksChanged,
  surroundingsChanged,
  wordsChanged,
} from "../src/changes";
import { partsOf } from "../src/parts";
import type { Remark, TextContent, TextVersion } from "../src/wire";

/** As `[gone]` and `{new}`. */
const shown = (before: string, now: string) =>
  wordsChanged(before, now)
    .map(({ is, text }) => (is === "same" ? text : is === "gone" ? `[${text}]` : `{${text}}`))
    .join("");

test.each([
  ["a word", "We ship on Monday.", "We ship on Friday.", "We ship on [Monday.]{Friday.}"],
  ["words side by side", "a red cup", "a large pot", "a [red cup]{large pot}"],
  ["words at the end", "Hello", "Hello Mika", "Hello{ Mika}"],
  [
    "a star beside words that stayed",
    "rm -rf a/* now",
    "rm -rf a/* then",
    "rm -rf a/* [now]{then}",
  ],
  [
    "words among marks",
    "- **Two** `cups` left",
    "- **Two** `pots` left",
    "- **Two** [`cups`]{`pots`} left",
  ],
  ["marks alone", "It is done.", "It is **done.**", "It is [done.]{**done.**}"],
  ["the level of a heading", "## News", "# News", "[##]{#} News"],
  [
    "the address of a link",
    "See [it](http://a) now",
    "See [it](http://b) now",
    "See [[it](http://a)]{[it](http://b)} now",
  ],
  ["a line break", "One\nTwo", "One Two", "One[\n]{ }Two"],
  ["all of it", "", "- Hello **there**", "{- Hello **there**}"],
])("what changed is shown where it is %s", (_case, before, now, pieces) => {
  expect(shown(before, now)).toBe(pieces);
});

test("what is shown is exactly the words of both versions, and only what differs is marked", () => {
  const words = ["a", "*a*", "**a**", "`a`", "a/*", "\n", "b"];
  const all = words.flatMap((x) => words.flatMap((y) => words.map((z) => `${x} ${y} ${z}`)));
  const wrong: string[] = [];
  for (const before of all) {
    for (const now of all) {
      const pieces = wordsChanged(before, now);
      const without = (is: string) =>
        pieces.flatMap((one) => (one.is === is ? [] : [one.text])).join("");
      const isMarked = pieces.some(({ is }) => is !== "same");
      if (without("gone") !== now || without("new") !== before || isMarked !== (before !== now)) {
        wrong.push(`${before} > ${now}`);
      }
    }
  }
  expect(wrong).toEqual([]);
});

const rows = (all: Row<{ text: string }>[]) =>
  all.map(({ now, was }) => {
    if (now === was || now?.text === was?.text) return now?.text;
    return `${was?.text ?? ""} > ${now?.text ?? ""}`;
  });
const parts = (before: string, now: string) => rows(partsChanged(partsOf(before), partsOf(now)));

test("parts that came and went stand at their places, beside the ones that were reworded", () => {
  const before = "One is here.\n\nTwo cups are left.\n\nThree goes.\n\nFour stays.";
  const now = "One is here.\n\nSomething else.\n\nTwo pots are left.\n\nFour stays.\n\nBye!";
  expect(parts(before, now)).toEqual([
    "One is here.",
    " > Something else.",
    "Two cups are left. > Two pots are left.",
    "Three goes. > ",
    "Four stays.",
    " > Bye!",
  ]);
});

test("what went stands before what came in its place", () => {
  expect(parts("One.\n\nRed cups.\n\nEnd.", "One.\n\nBlue pots.\n\nEnd.")).toEqual([
    "One.",
    "Red cups. > ",
    " > Blue pots.",
    "End.",
  ]);
});

test.each([
  [
    "a point put into a numbered list, with the number of the next",
    "1. a\n2. b",
    "1. a\n2. x\n3. b",
    2,
  ],
  ["a paragraph that begins with another number", "3.5 cups", "4.5 cups", 1],
  ["one that begins as a list would", "a\n\n12.50 euros", "a\n\n99.50 euros", 1],
  ["a list that begins with another number", "1. a\n2. b", "3. a\n4. b", 2],
  [
    "the address that a link names by a word",
    "[a][1]\n\n[1]: http://x",
    "[a][1]\n\n[1]: http://y",
    1,
  ],
  ["nothing but blank lines", "a\n\nb", "a\n\n\n\nb", 0],
])("%s", (_case, before, now, changes) => {
  const all = partsChanged(partsOf(before), partsOf(now));
  expect(all.filter((row) => row.now !== row.was)).toHaveLength(changes);
});

const remark = (first: number, text: string, id?: string): Remark => ({
  path: "a.ts",
  side: "now",
  first,
  last: first,
  commit: "",
  code: ["+x"],
  text,
  answers: id ? { id, who: "Nora", text: "?" } : null,
});

test("remarks are known again by what they answer, their code, their place or their words", () => {
  const at = (first: number, text: string, code: string, id?: string): Remark => ({
    ...remark(first, text, id),
    code: [code],
  });
  const before = [at(1, "a", "+1"), at(2, "b", "+2"), at(3, "c", "+3"), at(4, "d", "+4", "t")];
  const now = [at(1, "a", "+1"), at(8, "cc", "+3"), at(9, "d", "+9", "t"), at(5, "e", "+5")];
  expect(rows(remarksChanged(before, now))).toEqual(["a", "b > ", "c > cc", "d", " > e"]);
});

test.each([
  ["nothing", {}, {}],
  ["its words", { text: "other" }, {}],
  ["its file", { path: "b.ts" }, { isMoved: true }],
  ["its lines", { last: 4 }, { isMoved: true }],
  ["its side", { side: "before" }, { isMoved: true }],
  ["its code", { code: ["+y"] }, { hasOtherCode: true }],
  ["what it answers", { answers: { id: "t", who: "Nora", text: "!" } }, { hasOtherQuestion: true }],
] as const)("where %s is another, that is what a remark says", (_case, change, said) => {
  const was = remark(1, "a", "t");
  const same = { isMoved: false, hasOtherCode: false, hasOtherQuestion: false };
  const now = { ...was, ...change } as Remark;
  expect(surroundingsChanged(was, now)).toEqual({ ...same, ...said });
});

const by = (number: number, kind: "human" | "foreman") =>
  ({ number, author: { kind } }) as unknown as TextVersion;

test.each([
  ["the first, where the person read none for sure", ["foreman", "foreman", "foreman"], [], 1],
  ["the newest that they commented on", ["foreman", "foreman", "foreman"], [1, 2], 2],
  ["the newest that they wrote", ["foreman", "human", "foreman", "foreman"], [1], 2],
  ["none that is newer than that", ["foreman", "foreman"], [2], 1],
  ["nothing, where there is only one", ["foreman"], [1], undefined],
] as const)("a version is compared with %s", (_case, kinds, commented, number) => {
  const versions = kinds.map((kind, index) => by(index + 1, kind));
  const comments = commented.map((version) => ({ version }));
  expect(comparedWith(versions, comments)?.number).toBe(number);
});

test("two remarks at one place are kept apart by their order", () => {
  const before = [remark(1, "a"), remark(1, "b")];
  expect(rows(remarksChanged(before, [remark(1, "a"), remark(1, "c")]))).toEqual(["a", "b > c"]);
});

test("the words for a remark go on with it where the agent put it at other lines", () => {
  const at = (first: number, text: string, code: string) => ({
    ...remark(first, text),
    code: [code],
  });
  const before = [at(1, "a", "+x"), at(5, "b", "+y"), at(9, "c", "+z")];
  const now = [at(3, "aa", "+x"), at(7, "b", "+yy"), at(20, "new", "+n")];
  expect(goingOnFrom(now, before).map((one) => one?.text)).toEqual(["a", "b", undefined]);
  // Another remark stands at the lines where one was before.
  const pushed = [at(1, "new", "+n"), at(2, "aa", "+x")];
  expect(goingOnFrom(pushed, [at(1, "a", "+x")]).map((one) => one?.text)).toEqual([undefined, "a"]);
  // One is taken once, and the one at the same place comes first.
  const twins = [at(1, "a", "+x"), at(2, "b", "+x")];
  expect(goingOnFrom([at(3, "c", "+x"), at(1, "d", "+x")], twins)).toEqual([twins[1], twins[0]]);
});

test("whatever else is another in a version is named", () => {
  const content = {
    title: "Reply",
    to: "Mika",
    context: "Says no.",
    evidence: null,
    command: "send",
    last_line: true,
  } as TextContent;
  expect(othersChanged(content, { ...content })).toEqual([]);
  const other = { ...content, title: "a", to: "b", context: "c", evidence: "d", command: "e" };
  expect(othersChanged(content, { ...other, last_line: false })).toEqual([
    "the title",
    "where it goes",
    "the context",
    "the evidence",
    "the command",
    "the last line",
  ]);
});

test("pairs are as many as can be, in order, for lists of every kind", () => {
  // Every pair of lists of up to five out of two letters, beside the slow way that is surely right.
  const lists = Array.from({ length: 63 }, (_, n) => [...(n + 1).toString(2).slice(1)]);
  const most = (a: string[], b: string[]): number => {
    if (a.length === 0 || b.length === 0) return 0;
    if (a[0] === b[0]) return 1 + most(a.slice(1), b.slice(1));
    return Math.max(most(a.slice(1), b), most(a, b.slice(1)));
  };
  for (const a of lists) {
    for (const b of lists) {
      const pairs = alike(a, b);
      const label = `${a.join("")} and ${b.join("")}`;
      expect(pairs.length, label).toBe(most(a, b));
      expect(
        pairs.every(([x, y]) => a[x] === b[y]),
        label,
      ).toBe(true);
      const inOrder = pairs.every(([x, y], at) => {
        const [lastX, lastY] = pairs[at - 1] ?? [-1, -1];
        return x > lastX && y > lastY;
      });
      expect(inOrder, label).toBe(true);
    }
  }
});

test("a very long text that is all new is compared at once", () => {
  const long = (word: string) =>
    Array.from({ length: 4000 }, (_, n) => `${word}${n} ${word}${n + 1} ${word}.`).join("\n\n");
  const started = performance.now();
  for (const row of partsChanged(partsOf(long("a")), partsOf(long("b")))) {
    wordsChanged(row.was?.text ?? "", row.now?.text ?? "");
  }
  wordsChanged(long("a"), long("b"));
  expect(performance.now() - started).toBeLessThan(1500);
});
