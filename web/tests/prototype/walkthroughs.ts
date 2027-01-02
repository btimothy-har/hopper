import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { extname, join } from "node:path";
import { fileURLToPath } from "node:url";
import type { FileChange, FileType, Part, Thing } from "../../src/wire";
import type { MadeWalkthrough } from "../browser/walkthroughs";

// Whole examples as an agent writes them: `walkthrough.json` with the files it names. `change.diff` has what git says
// about the change, with every file whole.

const SAMPLES = fileURLToPath(new URL("walkthroughs/", import.meta.url));
const PAYLOAD = "walkthrough.json";
const CHANGE = "change.diff";
const TYPES: Record<string, FileType> = { ".svg": "image/svg+xml", ".png": "image/png" };

export const sampleNames = (): string[] =>
  readdirSync(SAMPLES).filter((name) => existsSync(join(SAMPLES, name, PAYLOAD)));

export const sampleFolder = (name: string) => join(SAMPLES, name);

const isFile = (path: string) => statSync(path).isFile();

/** One file of `git diff`, which is there as a whole. */
function readChange(text: string): FileChange {
  const [head = "", ...body] = text.split("\n");
  const begins = (words: string) => body.some((line) => line.startsWith(words));
  const isNew = begins("new file");
  const isRemoved = begins("deleted file");
  const lines = body
    .slice(body.findIndex((line) => line.startsWith("@@")) + 1)
    .filter((line) => /^[ +-]/.test(line));
  const count = (sign: string) => lines.filter((line) => line.startsWith(sign)).length;
  const part: Part = { now: isRemoved ? 0 : 1, before: isNew ? 0 : 1, lines };
  return {
    path: head.replace(/^.* b\/(before|now)\//, ""),
    was: null,
    kind: isNew ? "new" : isRemoved ? "removed" : "changed",
    added: count("+"),
    removed: count("-"),
    cut: null,
    parts: [part],
  };
}

const readDiff = (text: string): FileChange[] =>
  text
    .split(/^diff --git /m)
    .slice(1)
    .map(readChange);

// biome-ignore lint/suspicious/noExplicitAny: as loose as agents write it
type Written = any;

/** A thing as the server makes it tidy. */
export function tidy({ kind, name, from = "", versions, draw, points, ...only }: Written): Thing {
  const all: Written[] = versions ?? [only];
  // What an agent left unnamed is called by its file or its kind.
  return {
    kind,
    name: name ?? all[0]?.file ?? kind,
    from,
    ...(kind === "chart" && { draw: draw ?? "bars" }),
    versions: all.map((one) => ({
      name: "",
      ...(kind === "code" && { lines: only.lines ?? null }),
      ...one,
      points: { ...points, ...one.points },
    })),
  } as Thing;
}

export function readSample(name: string): MadeWalkthrough {
  const folder = sampleFolder(name);
  const { title, stops }: Written = JSON.parse(readFileSync(join(folder, PAYLOAD), "utf8"));
  const show: Thing[][] = stops.map((stop: Written) => stop.show.map(tidy));
  const changes = readDiff(readFileSync(join(folder, CHANGE), "utf8"));
  const files = readdirSync(folder)
    .filter((file) => file !== PAYLOAD && file !== CHANGE && isFile(join(folder, file)))
    .map((file) => ({
      name: file,
      type: TYPES[extname(file)] ?? "text/plain",
      content: readFileSync(join(folder, file)),
    }));
  return {
    title,
    stops: stops.map((stop: Written, index: number) => ({
      title: stop.title,
      words: stop.words,
      show: show[index] ?? [],
    })),
    files,
    changes,
  };
}
