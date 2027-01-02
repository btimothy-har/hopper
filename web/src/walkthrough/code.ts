import type { FileChange } from "../wire";
import { type Found, findPlace, type Place, rangeIn } from "./places";

/** A line of a file as it is now, or with `-` one that was removed and has the number that it had. */
export interface CodeLine {
  /** Stays the same wherever the file is drawn: `n14` is line 14 as it is now, `o12` was line 12 before. */
  key: string;
  sign: "+" | "-" | " ";
  number: number;
  text: string;
  /** Lines that were cut out of the file would come before it. */
  afterCut: boolean;
}

/** How many lines are shown around a change, and around a letter that is far from what is shown. */
const AROUND = 3;
const AROUND_LETTER = 2;

/** The lines that the server sent of a file, each with its number. */
export function linesIn({ parts }: FileChange): CodeLine[] {
  return parts.flatMap((part, at) => {
    let { now, before } = part;
    return part.lines.map((line, index): CodeLine => {
      const sign = line.startsWith("+") ? "+" : line.startsWith("-") ? "-" : " ";
      const number = sign === "-" ? before : now;
      if (sign !== "+") before += 1;
      if (sign !== "-") now += 1;
      return {
        key: `${sign === "-" ? "o" : "n"}${number}`,
        sign,
        number,
        text: line.slice(1),
        afterCut: at > 0 && index === 0,
      };
    });
  });
}

/** Parts that go over lines that were cut out fall into two there. */
const apart = (parts: CodeLine[][]): CodeLine[][] =>
  parts.flatMap((lines) => {
    const cuts = lines.flatMap(({ afterCut }, index) => (afterCut && index > 0 ? [index] : []));
    return [0, ...cuts].map((from, index) => lines.slice(from, cuts[index]));
  });

/** The lines that changed with a few around them, or all of a file where nothing did. */
export function changedParts(lines: CodeLine[]): CodeLine[][] {
  const parts: CodeLine[][] = [];
  // Not the line before the first one, which begins a part too.
  let shown = Number.NEGATIVE_INFINITY;
  lines.forEach((line, index) => {
    const around = lines.slice(Math.max(0, index - AROUND), index + AROUND + 1);
    if (!around.some(({ sign }) => sign !== " ")) return;
    if (shown !== index - 1) parts.push([]);
    parts.at(-1)?.push(line);
    shown = index;
  });
  return parts.length > 0 ? parts : [lines];
}

/** The lines that an agent asked for, such as `10-32, 40`, with those that were removed among them. */
function askedParts(lines: CodeLine[], asked: string): CodeLine[][] {
  return asked.split(",").flatMap((one) => {
    const range = rangeIn(one);
    if (!range) return [];
    const isIn = ({ sign, number }: CodeLine) =>
      sign !== "-" && number >= range[0] && number <= range[1];
    let from = lines.findIndex(isIn);
    if (from < 0) return [];
    // What was removed just above belongs to what came in its place.
    while (lines[from - 1]?.sign === "-") from -= 1;
    return [lines.slice(from, lines.findLastIndex(isIn) + 1)];
  });
}

/** The places in lines of code. What is there now comes first, since that is what an agent reads. */
export function codePlaces(lines: CodeLine[]): Place[] {
  const now = lines.filter(({ sign }) => sign !== "-");
  const gone = lines.filter(({ sign }) => sign === "-");
  // The number of a line that is gone would be taken for one that is there.
  return [...now, ...gone.map(({ key, text }) => ({ key, text }))];
}

export interface ShownCode {
  parts: CodeLine[][];
  /** What each letter means, in all of the file. */
  letters: Map<string, Found>;
}

/**
 * What to show of a file: the lines that were asked for or else the changes, and every line that a letter stands at,
 * which an agent may have left out of what it asked for.
 */
export function shownCode(
  lines: CodeLine[],
  asked: string | null | undefined,
  points: Record<string, string>,
  /** What else has to be there, by its keys: lines that somebody commented on. */
  also: string[][] = [],
): ShownCode {
  const wanted = asked ? askedParts(lines, asked) : [];
  const parts = wanted.length > 0 ? wanted : changedParts(lines);
  const letters = new Map<string, Found>();
  for (const [letter, words] of Object.entries(points)) {
    const near = findPlace(codePlaces(parts.flat()), words);
    const found = near.times > 0 ? near : findPlace(codePlaces(lines), words);
    letters.set(letter, found);
    const first = lines.findIndex(({ key }) => key === found.places[0]?.key);
    if (near.times > 0 || first < 0) continue;
    const until = first + found.places.length + AROUND_LETTER;
    parts.push(lines.slice(Math.max(0, first - AROUND_LETTER), until));
  }
  for (const keys of also) {
    const shown = new Set(parts.flat().map(({ key }) => key));
    if (shown.has(keys.at(-1) ?? "")) continue;
    parts.push(lines.filter(({ key }) => keys.includes(key) && !shown.has(key)));
    parts.sort(([a], [b]) => lines.indexOf(a as CodeLine) - lines.indexOf(b as CodeLine));
  }
  return { parts: apart(parts), letters };
}
