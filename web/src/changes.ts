import type { Part } from "./parts";
import type { Remark, TextComment, TextContent, TextVersion } from "./wire";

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

const wordsIn = (text: string) => text.match(/\n|[^\S\n]+|\S+/g) ?? [];

/**
 * Which words came and went, with all marks as they are written: what is the same and what is new are together exactly
 * the words of now, and what is the same and what is gone are those of before.
 */
export function wordsChanged(before: string, now: string): Piece[] {
  const [a, b] = [wordsIn(before), wordsIn(now)];
  const pieces: Piece[] = [];
  let [same, gone, fresh] = ["", "", ""];
  const flush = () => {
    if (gone) pieces.push({ is: "gone", text: gone });
    if (fresh) pieces.push({ is: "new", text: fresh });
    [gone, fresh] = ["", ""];
  };
  let [i, j] = [0, 0];
  for (const [x, y] of [...alike(a, b), [a.length, b.length] as const]) {
    const [left, came] = [a.slice(i, x).join(""), b.slice(j, y).join("")];
    if (left || came) {
      // A space alone between two changes does not part them.
      if ((gone || fresh) && /^[^\S\n]*$/.test(same)) {
        gone += same;
        fresh += same;
      } else {
        flush();
        if (same) pieces.push({ is: "same", text: same });
      }
      same = "";
      gone += left;
      fresh += came;
    }
    same += b[y] ?? "";
    [i, j] = [x + 1, y + 1];
  }
  flush();
  if (same) pieces.push({ is: "same", text: same });
  return pieces;
}

/** What stands at a place now and stood there before. One of the two is missing where it came or went. */
export type Row<Of> = { now: Of; was?: Of } | { now?: never; was: Of };

/** From 0 to 1. */
function likeness(a: string, b: string): number {
  const words = (text: string) => new Set(text.toLowerCase().match(/[\p{L}\p{N}]+/gu));
  const [one, other] = [words(a), words(b)];
  const shared = [...one].filter((word) => other.has(word)).length;
  return shared / Math.max(1, Math.min(one.size, other.size));
}

/** The parts of a text as they are now, with what each one was. Those that went stand where they were. */
export function partsChanged(before: Part[], now: Part[]): Row<Part>[] {
  const rows: Row<Part>[] = [];
  let [i, j] = [0, 0];
  const pairs = alike(
    before.map(({ text }) => text),
    now.map(({ text }) => text),
  );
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
  const was = goingOnFrom(now, before);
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

/** The lines that a remark is at, in words. */
export function whereIs({ path, side, first, last }: Remark): string {
  const lines = first === last ? `line ${first}` : `lines ${first} to ${last}`;
  return `${path}, ${lines}${side === "before" ? " of the code before the change" : ""}`;
}

/** What is another about a remark besides its words. */
export function surroundingsChanged(was: Remark, now: Remark) {
  const question = (one: Remark) => JSON.stringify([one.answers?.who, one.answers?.text]);
  return {
    isMoved: whereIs(was) !== whereIs(now),
    hasOtherCode: was.code.join("\n") !== now.code.join("\n"),
    hasOtherQuestion: question(was) !== question(now),
  };
}

/** What else is another, in words: it is not marked where it stands. */
export function othersChanged(before: TextContent, now: TextContent): string[] {
  const names: [keyof TextContent, string][] = [
    ["title", "the title"],
    ["to", "where it goes"],
    ["context", "the context"],
    ["evidence", "the evidence"],
    ["command", "the command"],
    ["last_line", "the last line"],
  ];
  return names.flatMap(([key, name]) => (before[key] === now[key] ? [] : [name]));
}

/**
 * What a version is compared with: the newest one before it that the person wrote or commented on, and so has read. With
 * none it is the first, which marks too much rather than too little.
 */
export function comparedWith(
  versions: TextVersion[],
  comments: Pick<TextComment, "version">[],
): TextVersion | undefined {
  const earlier = versions.slice(0, -1);
  const hasRead = ({ number, author }: TextVersion) =>
    author.kind === "human" || comments.some(({ version }) => version === number);
  return earlier.findLast(hasRead) ?? earlier[0];
}
