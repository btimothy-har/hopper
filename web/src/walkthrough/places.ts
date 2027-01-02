// A place in a thing that a walkthrough shows is words that stand there. An agent writes them for a letter, and a comment
// has them too, so that both are found in the same way.

/** One place: a line, a row, a picture, a box of a diagram, or a part of a page that has a label. */
export interface Place {
  /** Tells it from the others in the same thing. */
  key: string;
  /** What stands there. */
  text: string;
  /** As a person counts it, from 1. None where nothing is counted. */
  number?: number;
  /** What else stands there, for words that the first does not have. */
  more?: string;
}

export interface Found {
  /** All that the words mean. More than one only where they name a range. */
  places: Place[];
  /** How many places the words fit. The first one counts. */
  times: number;
}

const NOWHERE: Found = { places: [], times: 0 };

const RANGE = /^(?:lines?|rows?|steps?)?\s*(\d+)(?:\s*[-–]\s*(\d+))?$/i;

/** An agent writes a place from memory: spaces, quotes and backticks are not what tells two of them apart. */
const plain = (text: string) =>
  text
    .replace(/\s+/g, " ")
    .replace(/[`"“”]/g, "")
    .trim();

/** The ends of `12` or `lines 12-18`. */
export function rangeIn(text: string): [first: number, last: number] | null {
  const [, first, last = first] = RANGE.exec(text.trim()) ?? [];
  return first ? [Number(first), Number(last)] : null;
}

function byWords(places: Place[], wanted: string): Found | null {
  const low = wanted.toLowerCase();
  const fits: ((place: Place) => boolean)[] = [
    ({ text }) => plain(text) === wanted,
    ({ text }) => plain(text).toLowerCase() === low,
  ];
  return firstThat(places, fits);
}

function byPart(places: Place[], wanted: string): Found | null {
  const low = wanted.toLowerCase();
  return firstThat(places, [
    ({ text }) => plain(text).toLowerCase().includes(low),
    ({ more }) => more !== undefined && plain(more).toLowerCase().includes(low),
  ]);
}

/** What the first of the ways finds that finds anything. */
function firstThat(places: Place[], ways: ((place: Place) => boolean)[]): Found | null {
  for (const fits of ways) {
    const found = places.filter(fits);
    if (found[0]) return { places: [found[0]], times: found.length };
  }
  return null;
}

function byNumber(places: Place[], wanted: string): Found | null {
  const range = rangeIn(wanted);
  if (!range) return null;
  const found = places.filter(
    ({ number }) => number !== undefined && number >= range[0] && number <= range[1],
  );
  return found.length > 0 ? { places: found, times: 1 } : null;
}

/** Several lines that were copied out: from the first of them to the last. */
function bySeveral(places: Place[], wanted: string): Found | null {
  const lines = wanted.split("\n").filter((line) => line.trim());
  const [first] = lines;
  const last = lines.at(-1);
  if (first === undefined || last === undefined || lines.length < 2) return null;
  const start = findPlace(places, first);
  const from = places.findIndex((place) => place === start.places[0]);
  if (from < 0) return null;
  const rest = places.slice(from);
  const until = rest.indexOf(findPlace(rest, last).places[0] as Place);
  return until < 0 ? null : { places: rest.slice(0, until + 1), times: start.times };
}

/** The place that words mean. A number counts as one only where no place is called that. */
export function findPlace(places: Place[], words: string): Found {
  const wanted = plain(words);
  if (!wanted) return NOWHERE;
  return (
    bySeveral(places, words) ??
    byWords(places, wanted) ??
    byNumber(places, wanted) ??
    byPart(places, wanted) ??
    NOWHERE
  );
}

/** The letters that stand at each place, by its key. */
export type Marks = ReadonlyMap<string, string[]>;

export interface Lettered {
  marks: Marks;
  /** The letters that have a place. */
  found: ReadonlySet<string>;
}

/** Puts the letters of a thing at their places. */
export function putLetters(places: Place[], points: Record<string, string>): Lettered {
  const marks = new Map<string, string[]>();
  const found = new Set<string>();
  for (const [letter, words] of Object.entries(points)) {
    for (const { key } of findPlace(places, words).places) {
      marks.set(key, [...(marks.get(key) ?? []), letter]);
      found.add(letter);
    }
  }
  return { marks, found };
}

/** Every line of a text is a place. */
export const linesOf = (text: string): Place[] =>
  text
    .replace(/\r?\n$/, "")
    .split(/\r?\n/)
    .map((line, index) => ({ key: `l${index + 1}`, number: index + 1, text: line }));
