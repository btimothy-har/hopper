import { type Found, findPlace, type Place, rangeIn } from "./places";

/** A line of a file as it is now, or with `-` one that was removed and has the number that it had. */
export interface CodeLine {
  sign: "+" | "-" | " ";
  number: number;
  text: string;
}

/** A line and its key, which stays the same wherever the file is drawn: `n14` is there now, `o12` was before. */
export type KeyedLine = CodeLine & { key: string };

/** How many lines are shown around a change, and around a letter that is far from what is shown. */
const AROUND = 3;
const AROUND_LETTER = 2;

export const keyed = (lines: CodeLine[]): KeyedLine[] =>
  lines.map((line) => ({ ...line, key: `${line.sign === "-" ? "o" : "n"}${line.number}` }));

/** The lines that changed with a few around them, or all of a file where nothing did. */
export function changedParts(lines: KeyedLine[]): KeyedLine[][] {
  const parts: KeyedLine[][] = [];
  let shown = -1;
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
function askedParts(lines: KeyedLine[], asked: string): KeyedLine[][] {
  return asked.split(",").flatMap((one) => {
    const range = rangeIn(one);
    if (!range) return [];
    const isIn = ({ sign, number }: KeyedLine) =>
      sign !== "-" && number >= range[0] && number <= range[1];
    let from = lines.findIndex(isIn);
    if (from < 0) return [];
    // What was removed just above belongs to what came in its place.
    while (lines[from - 1]?.sign === "-") from -= 1;
    return [lines.slice(from, lines.findLastIndex(isIn) + 1)];
  });
}

/** The places in lines of code. What is there now comes first, since that is what an agent reads. */
function codePlaces(lines: KeyedLine[]): Place[] {
  const now = lines.filter(({ sign }) => sign !== "-");
  const gone = lines.filter(({ sign }) => sign === "-");
  // The number of a line that is gone would be taken for one that is there.
  return [...now, ...gone.map(({ key, text }) => ({ key, text }))];
}

export interface ShownCode {
  parts: KeyedLine[][];
  /** What each letter means, in all of the file. */
  letters: Map<string, Found>;
}

/**
 * What to show of a file: the lines that were asked for or else the changes, and every line that a letter stands at,
 * which an agent may have left out of what it asked for.
 */
export function shownCode(
  lines: KeyedLine[],
  asked: string | undefined,
  points: Record<string, string>,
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
  return { parts, letters };
}
