import type { Comment, Place as InWalkthrough, Line, Range, Spot, TextPlace, Thing } from "../wire";
import type { CodeLine } from "./code";
import { findPlace, type Place } from "./places";

// What can be commented on, and where each comment stands. The server keeps a place as numbers and words, and a thing
// on the page knows its places by their keys.

/** A place in a walkthrough, or in a version of a text in the outbox. */
export type About = InWalkthrough | InVersion;
export type InVersion = TextPlace & { version: number };

/** A comment on either. */
export type Written = Omit<Comment, "place"> & { place: About };

/** Something on the page that comments are about: a stop, a version of a thing, a file, or a text in the outbox. */
export interface Subject {
  /** Tells it from all others in the walkthrough. */
  slot: string;
  /** What is commented on. */
  name: string;
  whole: About;
  /** The places in it, in their order. */
  places: Place[];
  /**
   * What its places are called where they stand one under the other. Several can be taken at once then, and comments
   * stand among them. Of the parts of a text only one is taken.
   */
  list: "line" | "row" | "part" | null;
  /** Its places from one to another. */
  from: (first: Place, last: Place) => About;
  /** The first and the last place that a comment means. Nothing where it is about the whole, or about what is gone. */
  ends: (about: About) => [first: Place, last: Place] | null;
  has: (about: About) => boolean;
}

const LONGEST = 500;
/** The server takes no more words than this. Cut between letters, never inside one. */
const short = (text: string) => [...text].slice(0, LONGEST).join("");

const ofWhole = { places: [], list: null, ends: () => null };

export function stopSubject(stop: number): Subject {
  const whole: About = { on: "stop", stop };
  const has = (about: About) => about.on === "stop" && about.stop === stop;
  return { ...ofWhole, slot: `${stop}`, name: `stop ${stop}`, whole, from: () => whole, has };
}

const COUNTED: Thing["kind"][] = ["text", "table", "chart", "pictures"];
const LISTS: Partial<Record<Thing["kind"], "line" | "row">> = { text: "line", table: "row" };

/** Where a thing stands, counted from 1. */
export interface Where {
  stop: number;
  thing: number;
}

export function thingSubject(
  { stop, thing }: Where,
  version: number,
  { kind, name }: Pick<Thing, "kind" | "name">,
  places: Place[],
): Subject {
  const isCounted = COUNTED.includes(kind);
  const spot = ({ text, number }: Place): Spot => ({
    words: short(text),
    number: isCounted ? (number ?? null) : null,
  });
  const find = ({ words, number }: Spot) =>
    number === null
      ? findPlace(places, words).places[0]
      : places.find((place) => place.number === number);
  const on = { on: "thing", stop, thing, version } as const;
  const has = (about: About) =>
    about.on === "thing" &&
    about.stop === stop &&
    about.thing === thing &&
    about.version === version;
  return {
    slot: `${stop}/${thing}/${version}`,
    name,
    whole: { ...on, at: null },
    // What has no words and no number cannot be told from others.
    places: places.filter((place) => isCounted || place.text.trim()),
    list: LISTS[kind] ?? null,
    from: (first, last) => ({ ...on, at: { first: spot(first), last: spot(last) } }),
    ends: (about) => (has(about) && about.on === "thing" ? endsOf(about.at, find) : null),
    has,
  };
}

/** A file, in a thing of a stop or with `null` in the diff. */
export function fileSubject(
  where: (Where & { version: number }) | null,
  path: string,
  lines: CodeLine[],
): Subject {
  const places = lines.map(({ key, text, number }): Place => ({ key, text, number }));
  const on = { on: "file", path, stop: where?.stop ?? null } as const;
  const has = (about: About) => about.on === "file" && about.path === path;
  const find = ({ side, number }: Line) =>
    places.find(({ key }) => key === `${side === "before" ? "o" : "n"}${number}`);
  return {
    slot: where ? `${where.stop}/${where.thing}/${where.version}` : `diff/${path}`,
    name: path,
    whole: { ...on, at: null },
    places,
    list: "line",
    from: (first, last) => ({ ...on, at: { first: lineOf(first), last: lineOf(last) } }),
    ends: (about) => (has(about) && about.on === "file" ? endsOf(about.at, find) : null),
    has,
  };
}

const lineOf = ({ key, number = 0 }: Place): Line => ({
  side: key.startsWith("o") ? "before" : "now",
  number,
});

function endsOf<Of>(
  at: Range<Of> | null,
  find: (one: Of) => Place | undefined,
): [Place, Place] | null {
  const first = at && find(at.first);
  const last = at && find(at.last);
  return first && last ? [first, last] : null;
}

/** The places from one to another, whichever of them comes first. */
export function between({ places }: Subject, a: Place, b: Place): Place[] {
  const [from = 0, to = 0] = [places.indexOf(a), places.indexOf(b)].sort((x, y) => x - y);
  return places.slice(from, to + 1);
}

export function placesOf(subject: Subject, about: About): Place[] {
  const ends = subject.ends(about);
  return ends ? between(subject, ...ends) : [];
}

export interface Placed {
  /** Those on all of it, and those whose place is not shown here. */
  whole: Written[];
  /** The others, by the key of the last place that each means. */
  at: ReadonlyMap<string, Written[]>;
  /** Every place that a comment means. */
  commented: ReadonlySet<string>;
}

/** Where comments stand in a subject. `isShown` says of a place whether it is on the page. */
export function placeComments(
  subject: Subject,
  comments: Written[],
  isShown: (key: string) => boolean = () => true,
): Placed {
  const whole: Written[] = [];
  const at = new Map<string, Written[]>();
  const commented = new Set<string>();
  for (const comment of comments) {
    const { place } = comment;
    if (!subject.has(place)) continue;
    const places = placesOf(subject, place);
    const last = places.at(-1)?.key;
    if (last && isShown(last)) {
      at.set(last, [...(at.get(last) ?? []), comment]);
      for (const { key } of places) commented.add(key);
    } else if (!isElsewhere(subject, place)) whole.push(comment);
  }
  return { whole, at, commented };
}

/** A stop shows some lines of a file, and a comment on others was written in another stop or in the diff. */
const isElsewhere = ({ whole }: Subject, place: About) =>
  place.on === "file" && place.at !== null && whole.on === "file" && whole.stop !== place.stop;

/** The answers to each comment, by its number. */
export function answersIn(comments: Written[]): ReadonlyMap<number, Written[]> {
  const answers = new Map<number, Written[]>();
  for (const comment of comments) {
    const { place } = comment;
    if (place.on !== "comment") continue;
    answers.set(place.number, [...(answers.get(place.number) ?? []), comment]);
  }
  return answers;
}

/** Whether somebody else wrote it since the person read the others. */
export const isNew = (
  { author, number }: Pick<Comment, "author" | "number">,
  readThrough: number,
) => author.kind !== "human" && number > readThrough;

/**
 * How far the person has read, where the server keeps only the newest number: up to the first new one that was not
 * seen, so that none is taken for read because a later one was.
 */
export function readThrough(
  comments: Pick<Comment, "author" | "number">[],
  before: number,
  seen: ReadonlySet<number>,
) {
  let through = before;
  for (const comment of comments) {
    if (!isNew(comment, before)) continue;
    if (!seen.has(comment.number)) break;
    through = comment.number;
  }
  return through;
}
