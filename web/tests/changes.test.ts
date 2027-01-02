import { expect, test } from "vitest";
import {
  alike,
  goingOnFrom,
  othersChanged,
  partsChanged,
  type Row,
  remarksChanged,
  wordsChanged,
} from "../src/changes";
import { partsOf } from "../src/parts";
import type { Remark, TextContent } from "../src/wire";

/** As `[gone]` and `{new}`. */
const shown = (before: string, now: string) =>
  wordsChanged(before, now)
    .map(({ is, text }) => (is === "same" ? text : is === "gone" ? `[${text}]` : `{${text}}`))
    .join("");

test.each([
  ["a word", "We ship on Monday.", "We ship on Friday.", "We ship on [Monday.]{Friday.}"],
  ["words side by side", "a red cup", "a large pot", "a [red cup]{large pot}"],
  ["words at the end", "Hello", "Hello Mika", "Hello{ Mika}"],
  ["words among marks", "- **Two** `cups` left", "- **Two** `pots` left", "Two [cups]{pots} left"],
  ["marks alone", "It is done.", "It is **done.**", "It is [done.]{**done.**}"],
  ["the level of a heading", "## News", "# News", "[##]{#} News"],
  [
    "the address of a link",
    "See [it](https://a.example/1) now",
    "See [it](https://a.example/2) now",
    "See [[it](https://a.example/1)]{[it](https://a.example/2)} now",
  ],
  ["a line break", "One\nTwo", "One Two", "One[↵\n]{ }Two"],
  ["marks that came with a word", "Two cups", "Two **red** cups", "Two {**red** }cups"],
  [
    "a mark that moved to the next word",
    "Two *red* cups",
    "Two red *cups*",
    "Two [*red* cups]{red *cups*}",
  ],
  [
    "marks over other words",
    "Two **red cups** go",
    "Two red **cups go**",
    "Two [**red cups** go]{red **cups go**}",
  ],
  ["a sign in code", "```\n2 ** 3\n```", "```\n2 + 3\n```", "```\n2 [**]{+} 3\n```"],
  ["a sign that only looks like a mark", "2 ** 3", "2 + 3", "2 [**]{+} 3"],
  ["all of it", "", "Hello there", "{Hello there}"],
  ["a point that came", "", "- One **more**", "{One more}"],
  ["a point that went", "2. One less", "", "[One less]"],
])("what changed is shown where it is %s", (_case, before, now, pieces) => {
  expect(shown(before, now)).toBe(pieces);
});

test("whatever is another in the marks or the words is to be seen, and what is the same is not", () => {
  const words = ["a", "*a*", "**a**", "`a`", "b", "*b", "b*"];
  const all = words.flatMap((x) => words.flatMap((y) => words.map((z) => `${x} ${y} ${z}`)));
  const unseen: string[] = [];
  for (const before of all) {
    for (const now of all) {
      const pieces = wordsChanged(before, now);
      const of = (is: string) => pieces.filter((one) => one.is === is).map(({ text }) => text);
      const isSeen = of("gone").join("|") !== of("new").join("|");
      if (isSeen !== (before !== now)) unseen.push(`${before} > ${now}`);
    }
  }
  expect(unseen).toEqual([]);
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
  ["a point put into a numbered list leaves the others", "1. a\n2. b", "1. a\n2. x\n3. b", 1],
  ["a paragraph that begins with another number", "3.5 cups", "4.5 cups", 1],
  ["one that begins as a list would", "a\n\n12.50 euros", "a\n\n99.50 euros", 1],
  ["a list that begins with another number", "1. a\n2. b", "3. a\n4. b", 1],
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

test("remarks are known again by their place, or by what they answer", () => {
  const before = [remark(1, "a"), remark(2, "b"), remark(3, "c"), remark(4, "d", "t")];
  const now = [remark(1, "a"), remark(3, "cc"), remark(9, "d", "t"), remark(5, "e")];
  expect(rows(remarksChanged(before, now))).toEqual(["a", "b > ", "c > cc", "d", " > e"]);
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

test("another command and another place to go are named", () => {
  const content = { to: "Mika", command: "send", last_line: true } as TextContent;
  expect(othersChanged(content, { ...content, to: "Nora", command: "send 2" })).toEqual([
    "where it goes",
    "the command",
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
