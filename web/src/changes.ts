import type { Part } from "./parts";
import type { Remark, TextContent } from "./wire";

// What is another in a version of a text than in the one before it.

/** So many differences in one go are looked for. With more, all between the first and the last one counts as new. */
const MOST = 600;

/** Pairs what is alike in two lists, in their order, by the fewest differences (Myers). */
export function alike(a: readonly string[], b: readonly string[]): [number, number][] {
  let start = 0;
  while (start < a.length && start < b.length && a[start] === b[start]) start++;
  let [endA, endB] = [a.length, b.length];
  while (endA > start && endB > start && a[endA - 1] === b[endB - 1]) {
    endA--;
    endB--;
  }
  const pairs: [number, number][] = [];
  for (let i = 0; i < start; i++) pairs.push([i, i]);
  pairs.push(...between(a, b, start, endA, endB));
  for (let i = endA; i < a.length; i++) pairs.push([i, endB + i - endA]);
  return pairs;
}

function between(
  a: readonly string[],
  b: readonly string[],
  start: number,
  endA: number,
  endB: number,
): [number, number][] {
  const [n, m] = [endA - start, endB - start];
  if (n === 0 || m === 0) return [];
  const most = Math.min(n + m, MOST);
  const middle = most + 1;
  // How far into `a` each diagonal comes with so many differences.
  const far = new Int32Array(2 * most + 3);
  const before: Int32Array[] = [];
  for (let d = 0; d <= most; d++) {
    before.push(far.slice(middle - d - 1, middle + d + 2));
    for (let k = -d; k <= d; k += 2) {
      const [left = 0, right = 0] = [far[middle + k - 1], far[middle + k + 1]];
      let x = k === -d || (k !== d && left < right) ? right : left + 1;
      while (x < n && x - k < m && a[start + x] === b[start + x - k]) x++;
      far[middle + k] = x;
      if (x >= n && x - k >= m) return back(before, n, m, start);
    }
  }
  return [];
}

/** The way that `between` came, from its end. */
function back(before: Int32Array[], n: number, m: number, start: number): [number, number][] {
  const pairs: [number, number][] = [];
  let [x, y] = [n, m];
  for (let d = before.length - 1; d >= 0 && (x > 0 || y > 0); d--) {
    const far = before[d] as Int32Array;
    const at = (k: number) => far[k + d + 1] ?? 0;
    const k = x - y;
    const from = k === -d || (k !== d && at(k - 1) < at(k + 1)) ? k + 1 : k - 1;
    const fromX = d === 0 ? 0 : at(from);
    const fromY = d === 0 ? 0 : fromX - from;
    while (x > fromX && y > fromY) pairs.push([start + --x, start + --y]);
    [x, y] = [fromX, fromY];
  }
  return pairs.reverse();
}

export type Piece = { is: "same" | "new" | "gone"; text: string };

const MARK = /(?<=\S)\*\*|\*\*(?=\S)|`|(?<![\w*])\*(?=[^\s*])|(?<=[^\s*])\*(?![\w*])/g;
/** Without the marks that say how words look. */
const plain = (text: string) => text.replace(/\[([^\]]*)\]\([^)\s]*\)/g, "$1").replace(MARK, "");
const marksIn = (text: string) => (text.match(MARK) ?? []).join("");
/** Whether both have the same marks, and every word that is in both has its own. */
function isMarkedAlike(gone: string, fresh: string): boolean {
  if (marksIn(gone) !== marksIn(fresh) || plain(gone) === plain(fresh)) return false;
  const words = (text: string) => text.match(/\S+/g) ?? [];
  const marked = new Map(words(gone).map((word) => [plain(word), word]));
  return words(fresh).every((word) => (marked.get(plain(word)) ?? word) === word);
}
/** There a mark is a sign like any other. */
const IS_CODE = /^(?:`{3}|~{3}| {4}|\t)/;

const ADDRESS = /\]\(|\]:|:\/\//;
const BLOCK_MARK = /^(?:#{1,6}|[-*+]|\d{1,9}[.)])[^\S\n]+/;
const wordsIn = (text: string) => text.match(/\n|[^\S\n]+|\S+/g) ?? [];

/**
 * Which words came and went. The marks of Markdown are left out, but for those that are what changed: then the two sides
 * have other ones, or an address is among them.
 */
export function wordsChanged(before: string, now: string): Piece[] {
  // What came or went as a whole is drawn as what it is, without the mark that says so.
  const isWhole = !before || !now;
  const taken = (text: string) => wordsIn(isWhole ? text.replace(BLOCK_MARK, "") : text);
  const [a, b] = [taken(before), taken(now)];
  const runs: { same: string; gone: string; fresh: string }[] = [];
  let run = { same: "", gone: "", fresh: "" };
  let [i, j] = [0, 0];
  for (const [x, y] of [...alike(a, b), [a.length, b.length] as const]) {
    const [gone, fresh] = [a.slice(i, x).join(""), b.slice(j, y).join("")];
    if (gone || fresh) {
      // A space alone between two changes does not part them.
      const last = runs.at(-1);
      if (last && /^[^\S\n]*$/.test(run.same)) {
        last.gone += run.same + gone;
        last.fresh += run.same + fresh;
      } else runs.push({ ...run, gone, fresh });
      run = { same: "", gone: "", fresh: "" };
    }
    run.same += b[y] ?? "";
    [i, j] = [x + 1, y + 1];
  }
  const isCode = IS_CODE.test(before) || IS_CODE.test(now);
  const worded = (text: string) => (isCode ? text : plain(text));
  const pieces: Piece[] = [];
  const add = (is: Piece["is"], text: string) => {
    if (text) pieces.push({ is, text });
  };
  for (const [index, { same, gone, fresh }] of [...runs, run].entries()) {
    add("same", worded(index === 0 ? same.replace(BLOCK_MARK, "") : same));
    const isMarks =
      (!isWhole && !isMarkedAlike(gone, fresh)) || ADDRESS.test(gone) || ADDRESS.test(fresh);
    // A line break is to be seen too.
    const shown = (text: string) =>
      (isMarks ? text : worded(text)).replace(/^\n+$/, (all) => `↵${all}`);
    add("gone", shown(gone));
    add("new", shown(fresh));
  }
  return pieces;
}

/** What stands at a place now and stood there before. One of the two is missing where it came or went. */
export type Row<Of> = { now: Of; was?: Of } | { now?: never; was: Of };

/** By what a part is known again. A point that only moved up or down in its list is the same. */
const nameOf = (part: Part, index: number, all: Part[]) => {
  const isNext = all[index - 1]?.count === (part.count ?? 0) - 1;
  if (part.count === undefined) return part.text;
  const number = isNext ? 1 : part.count;
  return part.text.replace(/^\d+(?=[.)])/, `${number}`);
};

/** From 0 to 1. */
function likeness(a: string, b: string): number {
  const words = (text: string) =>
    new Set(
      plain(text)
        .toLowerCase()
        .match(/[\p{L}\p{N}]+/gu),
    );
  const [one, other] = [words(a), words(b)];
  const shared = [...one].filter((word) => other.has(word)).length;
  return shared / Math.max(1, Math.min(one.size, other.size));
}

/** The parts of a text as they are now, with what each one was. Those that went stand where they were. */
export function partsChanged(before: Part[], now: Part[]): Row<Part>[] {
  const rows: Row<Part>[] = [];
  let [i, j] = [0, 0];
  const pairs = alike(before.map(nameOf), now.map(nameOf));
  for (const [x, y] of [...pairs, [before.length, now.length] as const]) {
    rows.push(...reworded(before.slice(i, x), now.slice(j, y)));
    const same = now[y];
    if (same) rows.push({ now: same, was: same });
    [i, j] = [x + 1, y + 1];
  }
  return rows;
}

/** Where nothing is the same: what was worded anew, and before what came all that went. */
function reworded(before: Part[], now: Part[]): Row<Part>[] {
  let next = 0;
  const found = now.map(({ text }) => {
    // Only a few are looked at, so that a text that is all new is as quick.
    const near = before.slice(next, next + 10);
    const at = near.findIndex((old) => likeness(old.text, text) >= 0.5);
    if (at < 0) return -1;
    next += at + 1;
    return next - 1;
  });
  const rows: Row<Part>[] = [];
  let i = 0;
  const goneUpTo = (end: number) => {
    for (const was of before.slice(i, end)) rows.push({ was });
    i = Math.max(i, end);
  };
  // From the end, which old one the next pair has.
  const ahead: number[] = [];
  for (let j = now.length - 1, to = before.length; j >= 0; j--) {
    if ((found[j] ?? -1) >= 0) to = found[j] as number;
    ahead[j] = to;
  }
  now.forEach((part, j) => {
    goneUpTo(ahead[j] ?? 0);
    const was = before[found[j] ?? -1];
    rows.push(was ? { now: part, was } : { now: part });
    if (was) i++;
  });
  goneUpTo(before.length);
  return rows;
}

/** A remark has no name of its own: it is known by what it answers, or else by where it stands. */
const placeOf = ({ answers, path, side, first, last }: Remark) =>
  answers ? `answers ${answers.id}` : `${path} ${side} ${first}-${last}`;

/** For each remark the one of the other version at its place. Of several there, the first stands for the first. */
export function matching(remarks: Remark[], others: Remark[]): (Remark | undefined)[] {
  const left = [...others];
  return remarks.map((remark) => {
    const found = left.findIndex((other) => placeOf(other) === placeOf(remark));
    return found < 0 ? undefined : left.splice(found, 1)[0];
  });
}

/**
 * For each remark the one that it goes on from in a version before. An agent can have put it at other lines: then it is
 * known by its code, or by its words.
 */
export function goingOnFrom(remarks: Remark[], others: Remark[]): (Remark | undefined)[] {
  const found: (Remark | undefined)[] = remarks.map(() => undefined);
  const codeOf = ({ path, code }: Remark) => `${path}\n${code.join("\n")}`;
  // The code goes before the place: another remark may stand at the old lines by now.
  const ways = [
    (one: Remark) => `${placeOf(one)}\n${codeOf(one)}`,
    codeOf,
    ({ path, text }: Remark) => `${path}\n${text}`,
    placeOf,
    ({ text }: Remark) => text,
  ];
  for (const way of ways) {
    for (const [index, remark] of remarks.entries()) {
      found[index] ??= others.find((one) => !found.includes(one) && way(one) === way(remark));
    }
  }
  return found;
}

/** The remarks as they are now, with what each one was. Those that went stand where they were. */
export function remarksChanged(before: Remark[], now: Remark[]): Row<Remark>[] {
  const was = matching(now, before);
  const rows: Row<Remark>[] = now.map((remark, index) => {
    const old = was[index];
    return old ? { now: remark, was: old } : { now: remark };
  });
  before.forEach((old, index) => {
    if (was.includes(old)) return;
    const next = before.slice(index + 1).find((one) => was.includes(one));
    const at = rows.findIndex((row) => row.now && row.was === next);
    rows.splice(next && at >= 0 ? at : rows.length, 0, { was: old });
  });
  return rows;
}

/** What else is another, in words: the rest of the page does not show it. */
export function othersChanged(before: TextContent, now: TextContent): string[] {
  const names: [keyof TextContent, string][] = [
    ["to", "where it goes"],
    ["command", "the command"],
    ["last_line", "the last line"],
  ];
  return names.flatMap(([key, name]) => (before[key] === now[key] ? [] : [name]));
}
