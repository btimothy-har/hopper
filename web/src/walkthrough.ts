// A mock-up, never merged: what a walkthrough is made of, and the person's notes on it. Nothing here asks a server.
import type { ComponentChildren } from "preact";
import { useEffect, useState } from "preact/hooks";

export type Sign = "+" | "-" | " ";

export interface CodeLine {
  /** `n14` is line 14 as it is now, `o12` was line 12 before. */
  key: string;
  number: number;
  sign: Sign;
  text: string;
  mark?: string;
}

export interface Hunk {
  lines: CodeLine[];
}

export interface FileChange {
  path: string;
  kind: "New" | "Changed" | "Removed";
  hunks: Hunk[];
  added: number;
  removed: number;
}

/** A place a note can be on. */
export interface Place {
  stop?: string;
  file?: string;
  line?: string;
  /** A row of a list, such as one decision. */
  row?: string;
}

export interface RowItem {
  id: string;
  name: string;
  text: string;
  /** What else was weighed. */
  instead?: string;
}

export type Show =
  | { kind: "file"; path: string; folded?: boolean }
  | { kind: "before-after"; before: ComponentChildren; after: ComponentChildren }
  | { kind: "drawing"; panels: { name?: string; drawing: ComponentChildren }[] }
  /** A small page that the agent made itself. It runs in a frame that reaches nothing. */
  | { kind: "page"; name: string; html: string }
  | { kind: "rows"; look: "decided" | "holds" | "files"; rows: RowItem[] };

export interface Stop {
  id: string;
  title: string;
  /** A paragraph with a mark speaks about the lines, or the part of a picture, with the same letter. */
  words: { mark?: string; text: string }[];
  shows: Show[];
}

export interface Walkthrough {
  id: string;
  kind: "change" | "plan" | "pull";
  title: string;
  /** Who made the change, and who wrote the walkthrough. */
  by: string;
  guide: string;
  number: string;
  channel: string;
  stops: Stop[];
  files: FileChange[];
  /** What the agent would say to a colleague. */
  suggested?: { place: Place; by: string; text: string }[];
}

/** Reads a diff. A letter between `⟦` and `⟧` at the end of a line marks it, and is not part of it. */
export function change(path: string, kind: FileChange["kind"], diff: string): FileChange {
  const hunks: Hunk[] = [];
  let before = 1;
  let now = 1;
  for (const raw of diff.replace(/^\n|\n$/g, "").split("\n")) {
    const start = /^@@ (\d+) (\d+)/.exec(raw);
    if (start) {
      before = Number(start[1]);
      now = Number(start[2]);
      hunks.push({ lines: [] });
      continue;
    }
    const sign = (raw[0] ?? " ") as Sign;
    const [, text = "", mark] = /^(.*?)(?:\s*⟦(\w)⟧)?$/.exec(raw.slice(1)) ?? [];
    const number = sign === "-" ? before : now;
    if (sign !== "+") before += 1;
    if (sign !== "-") now += 1;
    const line = { key: `${sign === "-" ? "o" : "n"}${number}`, number, sign, text };
    hunks.at(-1)?.lines.push(mark ? { ...line, mark } : line);
  }
  const count = (sign: Sign) => hunks.flatMap((one) => one.lines).filter((l) => l.sign === sign);
  return { path, kind, hunks, added: count("+").length, removed: count("-").length };
}

export const fileName = (path: string) => path.slice(path.lastIndexOf("/") + 1);

const shownBy = (stop: Stop) => stop.shows.flatMap((one) => (one.kind === "file" ? one.path : []));

/** The number of the stop that shows a file, from 1, or `null`. */
export function stopOf(walk: Walkthrough, path: string): number | null {
  const found = walk.stops.findIndex((stop) => shownBy(stop).includes(path));
  return found < 0 ? null : found + 1;
}

export const unnamed = (walk: Walkthrough) =>
  walk.files.filter(({ path }) => stopOf(walk, path) === null);

export interface Note {
  id: string;
  place: Place;
  /** `null` is the person. */
  by: string | null;
  text: string;
  /** Goes to GitHub with the others. */
  picked: boolean;
  sent: boolean;
}

interface Kept {
  notes: Note[];
  seen: number[];
  went: boolean;
}

const KEPT = (id: string) => `hopper:mock-walkthrough:${id}`;
const listeners = new Set<() => void>();

function read(walk: Walkthrough): Kept {
  const text = sessionStorage.getItem(KEPT(walk.id));
  if (text) return JSON.parse(text);
  const notes = (walk.suggested ?? []).map((one, index) => {
    return { ...one, id: `s${index}`, picked: false, sent: false };
  });
  return { notes, seen: [], went: false };
}

export function useKeptWalk(walk: Walkthrough) {
  const [kept, setKept] = useState(() => read(walk));
  useEffect(() => {
    const again = () => setKept(read(walk));
    again();
    listeners.add(again);
    return () => {
      listeners.delete(again);
    };
  }, [walk]);
  const write = (alter: (now: Kept) => Kept) => {
    sessionStorage.setItem(KEPT(walk.id), JSON.stringify(alter(read(walk))));
    for (const listener of listeners) listener();
  };
  const notes = (alter: (notes: Note[]) => Note[]) =>
    write((now) => ({ ...now, notes: alter(now.notes) }));
  return {
    ...kept,
    add: (place: Place, text: string) =>
      notes((all) => [
        ...all,
        { id: `n${Date.now()}`, place, by: null, text, picked: true, sent: false },
      ]),
    alter: (id: string, how: Partial<Note>) =>
      notes((all) => all.map((one) => (one.id === id ? { ...one, ...how } : one))),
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

export const samePlace = (a: Place, b: Place) =>
  a.file || b.file ? a.file === b.file && a.line === b.line : a.stop === b.stop && a.row === b.row;

/** What a place is called, in a list of notes and in what is sent. */
export function placeName(walk: Walkthrough, { stop, file, line, row }: Place): string {
  if (file && line) {
    return `${fileName(file)}, ${line.startsWith("o") ? "removed line" : "line"} ${line.slice(1)}`;
  }
  if (file) return fileName(file);
  const index = walk.stops.findIndex(({ id }) => id === stop);
  const at = walk.stops[index];
  const rows = at?.shows.flatMap((one) => (one.kind === "rows" ? one.rows : [])) ?? [];
  const named = rows.find(({ id }) => id === row);
  return named ? named.name : `Stop ${index + 1}: ${at?.title ?? ""}`;
}
