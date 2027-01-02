// A trial, never merged. Reads the payload of a walkthrough, finds the places in it, and keeps the person's notes.
// Whatever an agent wrote, something of it is shown: what does not fit becomes text, and never an error.
import { useEffect, useState } from "preact/hooks";

/** What a thing shows, in one of its versions. */
export interface Content {
  name: string;
  text?: string;
  file?: string;
  url?: string;
  steps?: { file: string; text: string }[];
  points: Record<string, string>;
}

export const KINDS = [
  "code",
  "text",
  "table",
  "chart",
  "diagram",
  "pictures",
  "link",
  "page",
] as const;
export type Kind = (typeof KINDS)[number];

export interface Thing {
  kind: Kind;
  name: string;
  from: string;
  versions: [Content, ...Content[]];
  /** Of code, the part to show. */
  lines?: string;
  draw: "bars" | "lines";
}

export interface Stop {
  title: string;
  words: string;
  show: Thing[];
}

/** What Hopper knows by itself, and no payload says. */
export interface Known {
  id: string;
  kind: "change" | "plan" | "pull";
  by: string;
  guide: string;
  number: string;
  channel: string;
  suggested?: { stop: number; file: string; lines: string; text: string }[];
  begun?: { stop: number; file: string; lines: string; text: string; answer: string }[];
}

export interface Walk extends Known {
  title: string;
  stops: Stop[];
  files: FileChange[];
  /** What the payload had wrong, for counting. Nobody sees it on the page. */
  wrong: string[];
}

// ---- reading

type Loose = Record<string, unknown>;
const isObject = (value: unknown): value is Loose =>
  typeof value === "object" && value !== null && !Array.isArray(value);
const words = (value: unknown): string =>
  typeof value === "string" ? value : Array.isArray(value) ? value.map(words).join("\n\n") : "";
const list = (value: unknown): unknown[] =>
  Array.isArray(value) ? value : value === undefined || value === null ? [] : [value];

function readPoints(value: unknown): Record<string, string> {
  if (!isObject(value)) return {};
  return Object.fromEntries(
    Object.entries(value)
      .map(([letter, place]) => [letter.replace(/[()]/g, ""), `${place}`])
      .filter(([letter]) => letter),
  );
}

function readContent(raw: Loose, shared: Record<string, string>): Content {
  const { text, file, url, steps } = raw;
  const content: Content = {
    name: words(raw.name),
    points: { ...shared, ...readPoints(raw.points) },
  };
  if (typeof text === "string") content.text = text;
  else if (text !== undefined) content.text = JSON.stringify(text, null, 2);
  if (typeof file === "string") content.file = file;
  if (typeof url === "string") content.url = url;
  if (Array.isArray(steps)) {
    content.steps = steps.map((step) =>
      isObject(step)
        ? { file: words(step.file), text: words(step.text) }
        : { file: words(step), text: "" },
    );
  }
  return content;
}

function readThing(raw: unknown, wrong: string[]): Thing {
  const fallback = (why: string): Thing => {
    wrong.push(why);
    const name = isObject(raw) ? words(raw.name) : "";
    const text =
      isObject(raw) && typeof raw.text === "string" ? raw.text : JSON.stringify(raw, null, 2);
    const only: Content = { name: "", text, points: isObject(raw) ? readPoints(raw.points) : {} };
    return { kind: "text", name, from: "", versions: [only], draw: "bars" };
  };
  if (!isObject(raw)) return fallback("a thing that is no object");
  const kind = KINDS.find((one) => one === raw.kind);
  if (!kind) return fallback(`unknown kind ${words(raw.kind)}`);
  const shared = readPoints(raw.points);
  const versions = list(raw.versions).filter(isObject);
  const contents = versions.map((one) => readContent(one, shared));
  const [first = readContent({ ...raw, name: "" }, {}), ...others] = contents;
  const has = [first, ...others].every(
    ({ text, file, url, steps }) => text !== undefined || file || url || steps,
  );
  if (!has) return fallback(`${kind} without content`);
  const lines = typeof raw.lines === "number" ? `${raw.lines}` : words(raw.lines);
  return {
    kind,
    name: words(raw.name),
    from: words(raw.from),
    versions: [first, ...others],
    ...(lines ? { lines } : {}),
    draw: raw.draw === "lines" ? "lines" : "bars",
  };
}

/** Reads `walkthrough.json`, as far as it can be read. */
export function readPayload(text: string): Pick<Walk, "title" | "stops" | "wrong"> {
  const wrong: string[] = [];
  let raw: unknown;
  try {
    raw = JSON.parse(text);
  } catch (error) {
    wrong.push(`no JSON: ${error}`);
  }
  if (!isObject(raw) || list(raw.stops).length === 0) {
    if (wrong.length === 0) wrong.push("no stops");
    const shown: Thing = {
      kind: "text",
      name: "walkthrough.json",
      from: "",
      versions: [{ name: "", text, points: {} }],
      draw: "bars",
    };
    return {
      title: (isObject(raw) && words(raw.title)) || "Walkthrough",
      stops: [{ title: "As it was written", words: "", show: [shown] }],
      wrong,
    };
  }
  const stops = list(raw.stops).map((one): Stop => {
    if (!isObject(one)) return { title: words(one), words: "", show: [] };
    return {
      title: words(one.title),
      words: words(one.words),
      show: list(one.show).map((thing) => readThing(thing, wrong)),
    };
  });
  return { title: words(raw.title) || "Walkthrough", stops, wrong };
}

/** Splits CSV. A table in Markdown or with tabs is taken too. */
export function readTable(text: string): { head: string[]; rows: string[][] } {
  const lines = text.trim().split(/\r?\n/);
  if (lines[0]?.trim().startsWith("|")) {
    const cells = lines
      .filter((line) => !/^[\s|:-]+$/.test(line))
      .map((line) =>
        line
          .trim()
          .replace(/^\||\|$/g, "")
          .split("|"),
      )
      .map((row) => row.map((cell) => cell.trim()));
    const [head = [], ...rows] = cells;
    return { head, rows };
  }
  const comma = lines[0]?.includes("\t") ? "\t" : ",";
  const rows: string[][] = [[]];
  let cell = "";
  let quoted = false;
  const all = text.trim();
  for (let index = 0; index < all.length; index += 1) {
    const sign = all[index];
    if (quoted) {
      if (sign === '"' && all[index + 1] === '"') {
        cell += '"';
        index += 1;
      } else if (sign === '"') quoted = false;
      else cell += sign;
    } else if (sign === '"' && cell.trim() === "") {
      cell = "";
      quoted = true;
    } else if (sign === comma || sign === "\n") {
      rows.at(-1)?.push(cell.trim());
      cell = "";
      if (sign === "\n") rows.push([]);
    } else cell += sign;
  }
  rows.at(-1)?.push(cell.trim());
  const [head = [], ...others] = rows;
  return { head, rows: others.filter((row) => row.some(Boolean)) };
}

/** `1 808`, `1,808` and `31 ms` are numbers too. */
export function numberIn(cell: string | undefined): number | null {
  const found = /^[^\d-]{0,2}(-?\d[\d ,]*(?:\.\d+)?)\s*[^\d\s]{0,4}$/.exec((cell ?? "").trim());
  if (!found?.[1]) return null;
  const value = Number(found[1].replace(/[ ,]/g, ""));
  return Number.isFinite(value) ? value : null;
}

// ---- places

/** One place in a thing: a line, a row, a step, a box of a diagram, or a part of a page that has a label. */
export interface Spot {
  key: string;
  /** As the agent counts it, from 1. None where nothing is counted. */
  number?: number;
  /** What stands there. */
  text: string;
  /** What else stands there, where the first does not find it. */
  more?: string;
}

const plain = (text: string) =>
  text
    .replace(/\s+/g, " ")
    .replace(/[`"“”]/g, "")
    .trim();

/**
 * The places that words of an agent mean, and how many places they would fit. The first one counts.
 */
export function find(spots: Spot[], wanted: string): { spots: Spot[]; times: number } {
  const want = plain(wanted);
  if (!want) return { spots: [], times: 0 };
  const among = (fits: (spot: Spot) => boolean) => {
    const found = spots.filter(fits);
    return found[0] ? { spots: [found[0]], times: found.length } : null;
  };
  const numbers = /^(?:lines?|rows?|steps?)?\s*(\d+)(?:\s*[-–]\s*(\d+))?$/i.exec(want);
  const byNumber = () => {
    if (!numbers) return null;
    const first = Number(numbers[1]);
    const last = Number(numbers[2] ?? first);
    const found = spots.filter(({ number }) => number && number >= first && number <= last);
    return found.length > 0 ? { spots: found, times: 1 } : null;
  };
  const low = want.toLowerCase();
  const several = wanted.trim().split("\n").filter(Boolean);
  if (several.length > 1) {
    const first = find(spots, several[0] ?? "");
    const last = find(spots, several.at(-1) ?? "");
    const from = spots.indexOf(first.spots[0] as Spot);
    const to = spots.indexOf(last.spots[0] as Spot);
    if (from >= 0 && to >= from) return { spots: spots.slice(from, to + 1), times: first.times };
  }
  return (
    among(({ text }) => plain(text) === want) ??
    among(({ text }) => plain(text).toLowerCase() === low) ??
    byNumber() ??
    among(({ text }) => plain(text).toLowerCase().includes(low)) ??
    among(({ more }) => more !== undefined && plain(more).toLowerCase().includes(low)) ?? {
      spots: [],
      times: 0,
    }
  );
}

export const textSpots = (text: string): Spot[] =>
  text
    .replace(/\n$/, "")
    .split("\n")
    .map((line, index) => ({ key: `l${index + 1}`, number: index + 1, text: line }));

export const rowSpots = (rows: string[][]): Spot[] =>
  rows.map((row, index) => ({
    key: `r${index + 1}`,
    number: index + 1,
    text: row[0] ?? "",
    more: row.join(" "),
  }));

// ---- code

export type Sign = "+" | "-" | " ";

export interface CodeLine {
  /** `n14` is line 14 as it is now, `o12` was line 12 before. */
  key: string;
  number: number;
  sign: Sign;
  text: string;
}

export interface FileChange {
  path: string;
  kind: "New" | "Changed" | "Removed" | "Unchanged";
  /** All of the file, with what was removed. */
  lines: CodeLine[];
  added: number;
  removed: number;
}

const AROUND = 3;

/** The parts of a file that changed, with a few lines around each. */
export function hunks({ lines, kind }: FileChange): CodeLine[][] {
  if (kind === "Unchanged") return [lines];
  const near = lines.map((_, index) =>
    lines.slice(Math.max(0, index - AROUND), index + AROUND + 1).some(({ sign }) => sign !== " "),
  );
  const parts: CodeLine[][] = [];
  lines.forEach((line, index) => {
    if (!near[index]) return;
    if (!near[index - 1]) parts.push([]);
    parts.at(-1)?.push(line);
  });
  return parts;
}

/** The lines that an agent asked for, with what was removed among them. All changes when it asked for none. */
export function part(file: FileChange, asked: string | undefined): CodeLine[][] {
  const parts = (asked ?? "").split(/\s*,\s*/).flatMap((one) => {
    const found = /(\d+)(?:\s*[-–]\s*(\d+))?/.exec(one);
    if (!found) return [];
    const first = Number(found[1]);
    const last = Number(found[2] ?? first);
    const from = file.lines.findIndex(({ sign, number }) => sign !== "-" && number >= first);
    if (from < 0) return [];
    const until = file.lines.findLastIndex(({ sign, number }) => sign !== "-" && number <= last);
    let start = from;
    while (file.lines[start - 1]?.sign === "-") start -= 1;
    return [file.lines.slice(start, until + 1)];
  });
  return parts.some((one) => one.length > 0) ? parts : hunks(file);
}

export const codeSpots = (lines: CodeLine[]): Spot[] => [
  // What is there now comes first: that is what an agent reads.
  ...lines
    .filter(({ sign }) => sign !== "-")
    .map(({ key, number, text }) => ({ key, number, text })),
  ...lines.filter(({ sign }) => sign === "-").map(({ key, text }) => ({ key, text })),
];

export const fileName = (path: string) => path.slice(path.lastIndexOf("/") + 1);

const samePath = (a: string, b: string) => a.replace(/^\.?\//, "") === b.replace(/^\.?\//, "");

export const fileOf = (walk: Walk, path: string | undefined) =>
  walk.files.find((one) => samePath(one.path, path ?? ""));

/** The number of the stop that shows a file, from 1, or `null`. */
export function stopOf(walk: Walk, path: string): number | null {
  const found = walk.stops.findIndex(({ show }) =>
    show.some(
      ({ kind, versions }) =>
        kind === "code" && versions.some(({ file }) => file && samePath(file, path)),
    ),
  );
  return found < 0 ? null : found + 1;
}

export const unnamed = (walk: Walk) => walk.files.filter(({ path }) => !stopOf(walk, path));

// ---- loading

const loaded = new Map<string, Promise<Walk>>();

const fetched = async (address: string) => {
  const answer = await fetch(address);
  if (!answer.ok) throw new Error(`${address} is not there`);
  return answer;
};

async function load(known: Known): Promise<Walk> {
  const base = `/walk/${known.id}`;
  const [payload, files] = await Promise.all([
    fetched(`${base}/files/walkthrough.json`).then((answer) => answer.text()),
    fetched(`${base}/change`).then((answer) => answer.json() as Promise<FileChange[]>),
  ]);
  return { ...known, ...readPayload(payload), files };
}

export function useWalk(known: Known | undefined): Walk | null {
  const [walk, setWalk] = useState<Walk | null>(null);
  useEffect(() => {
    if (!known) return;
    const now = loaded.get(known.id) ?? load(known);
    loaded.set(known.id, now);
    now.then(setWalk, () => loaded.delete(known.id));
  }, [known]);
  return walk;
}

const contents = new Map<string, Promise<string>>();

/** The texts of all versions of a thing. Some are in files beside the payload. `null` until all are here. */
export function useTexts(walk: Walk, { versions, kind }: Thing): string[] | null {
  const [texts, setTexts] = useState<string[] | null>(null);
  useEffect(() => {
    let gone = false;
    const each = versions.map(({ text, file }) => {
      // A picture is fetched by the browser, and code comes from git.
      if (text !== undefined || !file || kind === "pictures" || kind === "code") return text ?? "";
      const of = `/walk/${walk.id}/files/${file}`;
      const now =
        contents.get(of) ??
        fetched(of).then(
          (answer) => answer.text(),
          () => `${file} is not there.`,
        );
      contents.set(of, now);
      return now;
    });
    Promise.all(each).then((got) => !gone && setTexts(got));
    return () => {
      gone = true;
    };
  }, [walk, versions, kind]);
  return texts;
}

// ---- notes

/** Where a note is. `on` is a stop, a file, or one version of a thing, and the keys are places in that. */
export interface Place {
  on: string;
  stop: number;
  first?: string;
  last?: string;
  /** What it is called, for the person and for the agent alike. */
  label: string;
  /** What stood there. */
  quote?: string;
}

export interface Note {
  id: string;
  place: Place;
  /** `null` is the person. */
  by: string | null;
  text: string;
  /** Goes to GitHub with the others. */
  picked: boolean;
  sent: boolean;
  /** What was said under it since. `by` is `null` for the person. */
  talk: { by: string | null; text: string }[];
  /** Whether the newest answer was on the screen. */
  read: boolean;
  /** What the agent is going to say, where that is written down. */
  answer?: string;
}

interface Kept {
  notes: Note[];
  seen: number[];
  went: boolean;
}

const KEPT = (id: string) => `hopper:trial-walkthrough:${id}`;
const listeners = new Set<() => void>();

const lineWords = (first: CodeLine, last: CodeLine) => {
  const gone = first.sign === "-" ? "removed " : "";
  if (first === last) return `${gone}line ${first.number}`;
  const until = last.sign === "-" && !gone ? "removed line " : "";
  return `${gone}lines ${first.number}-${until}${last.number}`;
};

export function codePlace(file: FileChange, lines: CodeLine[], stop: number): Place {
  const first = lines[0];
  const last = lines.at(-1);
  const place = { on: `file:${file.path}`, stop };
  if (!first || !last) return { ...place, label: file.path };
  return {
    ...place,
    first: first.key,
    last: last.key,
    label: `${file.path}, ${lineWords(first, last)}`,
    quote: lines.map(({ text }) => text).join("\n"),
  };
}

function begin(walk: Walk): Kept {
  const note = (
    one: { stop: number; file: string; lines: string; text: string },
    id: string,
    rest: Partial<Note>,
  ): Note[] => {
    const file = fileOf(walk, one.file);
    if (!file) return [];
    const found = find(codeSpots(file.lines), one.lines).spots.map(({ key }) => key);
    const lines = file.lines.filter(({ key }) => found.includes(key));
    const place = codePlace(file, lines, one.stop);
    const fresh = { by: null, picked: true, sent: false, talk: [], read: true };
    return [{ ...fresh, id, place, text: one.text, ...rest }];
  };
  const suggested = (walk.suggested ?? []).flatMap((one, index) =>
    note(one, `s${index}`, { by: walk.guide, picked: false }),
  );
  const begun = (walk.begun ?? []).flatMap((one, index) =>
    note(one, `b${index}`, { answer: one.answer }),
  );
  return { notes: [...suggested, ...begun], seen: [], went: false };
}

function read(walk: Walk): Kept {
  const text = sessionStorage.getItem(KEPT(walk.id));
  return text ? JSON.parse(text) : begin(walk);
}

const ANSWER = "I have read this. I am only played here, so I say the same to everything.";
const THINKS = 3000;
const answering = new Set<string>();

function save(walk: Walk, alter: (now: Kept) => Kept) {
  sessionStorage.setItem(KEPT(walk.id), JSON.stringify(alter(read(walk))));
  for (const listener of listeners) listener();
}

/** Plays the agent: every note whose last word is the person's gets an answer. */
function answerAll(walk: Walk) {
  // What went to GitHub is for the colleague.
  if (walk.kind === "pull") return;
  for (const { id, sent, talk } of read(walk).notes) {
    const key = `${walk.id} ${id}`;
    if (!sent || (talk.length > 0 && talk.at(-1)?.by !== null) || answering.has(key)) continue;
    answering.add(key);
    setTimeout(() => {
      answering.delete(key);
      save(walk, (now) => ({
        ...now,
        notes: now.notes.map((one) => {
          if (one.id !== id) return one;
          const text = (one.talk.length === 0 && one.answer) || ANSWER;
          return { ...one, read: false, talk: [...one.talk, { by: walk.guide, text }] };
        }),
      }));
    }, THINKS);
  }
}

export function useKeptWalk(walk: Walk) {
  const [kept, setKept] = useState(() => read(walk));
  useEffect(() => {
    const again = () => setKept(read(walk));
    again();
    listeners.add(again);
    return () => {
      listeners.delete(again);
    };
  }, [walk]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: each change may leave something to answer
  useEffect(() => answerAll(walk), [walk, kept]);
  const write = (alter: (now: Kept) => Kept) => save(walk, alter);
  const notes = (alter: (notes: Note[]) => Note[]) =>
    write((now) => ({ ...now, notes: alter(now.notes) }));
  const change = (id: string, how: (note: Note) => Partial<Note>) =>
    notes((all) => all.map((one) => (one.id === id ? { ...one, ...how(one) } : one)));
  return {
    ...kept,
    add: (place: Place, text: string) =>
      notes((all) => {
        const fresh = { by: null, picked: true, sent: false, talk: [], read: true };
        return [...all, { ...fresh, id: `n${Date.now()}`, place, text }];
      }),
    alter: (id: string, how: Partial<Note>) => change(id, () => how),
    say: (id: string, text: string) =>
      change(id, ({ talk }) => ({ talk: [...talk, { by: null, text }] })),
    remove: (id: string) => notes((all) => all.filter((one) => one.id !== id)),
    send: (which: Note[]) =>
      notes((all) =>
        all.map((one) => (which.some(({ id }) => id === one.id) ? { ...one, sent: true } : one)),
      ),
    see: (step: number) =>
      write((now) => (now.seen.includes(step) ? now : { ...now, seen: [...now.seen, step] })),
    goAhead: () => write((now) => ({ ...now, went: true })),
  };
}

export type KeptWalk = ReturnType<typeof useKeptWalk>;
