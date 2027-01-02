import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { extname, join } from "node:path";
import { fileURLToPath } from "node:url";
import type { FileChange, FileType, Part, Thing } from "../../src/wire";
import type { MadeWalkthrough } from "../browser/walkthroughs";

// Whole examples as an agent writes them: `walkthrough.json` with the files it names, and the change in `before` and
// `now`, which stand for the two commits.

const SAMPLES = fileURLToPath(new URL("walkthroughs/", import.meta.url));
const TYPES: Record<string, FileType> = { ".svg": "image/svg+xml", ".png": "image/png" };

export const sampleNames = (): string[] =>
  readdirSync(SAMPLES).filter((name) => existsSync(join(SAMPLES, name, "walkthrough.json")));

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

function readUnchanged(folder: string, path: string): FileChange {
  const lines = readFileSync(join(folder, path), "utf8").replace(/\n$/, "").split("\n");
  return {
    path,
    was: null,
    kind: "unchanged",
    added: 0,
    removed: 0,
    cut: null,
    parts: [{ now: 1, before: 1, lines: lines.map((line) => ` ${line}`) }],
  };
}

function diffOf(folder: string): FileChange[] {
  const how = ["--no-index", "--no-color", "--no-renames", "--no-ext-diff", "-U100000"];
  let text = "";
  try {
    execFileSync("git", ["diff", ...how, "before", "now"], { cwd: folder, stdio: "pipe" });
  } catch (error) {
    // Git says 1 where there is a difference.
    text = String((error as { stdout: Buffer }).stdout);
  }
  return text
    .split(/^diff --git /m)
    .slice(1)
    .map(readChange);
}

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
  const folder = join(SAMPLES, name);
  const { title, stops }: Written = JSON.parse(
    readFileSync(join(folder, "walkthrough.json"), "utf8"),
  );
  const show: Thing[][] = stops.map((stop: Written) => stop.show.map(tidy));
  const changes = diffOf(folder);
  const shown = show
    .flat()
    .flatMap((thing) => (thing.kind === "code" ? thing.versions.map(({ file }) => file) : []));
  const unchanged = [...new Set(shown)]
    .filter((path) => !changes.some((one) => one.path === path))
    .filter((path) => existsSync(join(folder, "now", path)))
    .map((path) => readUnchanged(join(folder, "now"), path));
  const files = readdirSync(folder)
    .filter((file) => file !== "walkthrough.json" && isFile(join(folder, file)))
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
    changes: [...changes, ...unchanged],
  };
}
