import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import type { RepositoryFile } from "../../src/views/walkthrough/CodeFile";
import type { CodeLine } from "../../src/walkthrough/code";
import type { Stop, Thing, Version } from "../../src/walkthrough/things";

/** What is drawn on the bench: some stops, the files of the repository and those that came with the walkthrough. */
export interface Bench {
  stops: Stop[];
  code: RepositoryFile[];
  files: Record<string, string | Buffer>;
}

const SAMPLES = fileURLToPath(new URL("../prototype/walkthroughs/", import.meta.url));
const HEAD = /^diff --git .* b\/(?:before|now)\/(.+)$/;

/** One file of `git diff`, whole, since it was asked for with more context than any file has. */
function readFile(text: string): RepositoryFile {
  const [head = "", ...body] = text.split("\n");
  const isNew = body.some((line) => line.startsWith("new file"));
  const isRemoved = body.some((line) => line.startsWith("deleted file"));
  const lines: CodeLine[] = [];
  let [before, now] = [0, 0];
  for (const line of body.slice(body.findIndex((one) => one.startsWith("@@")) + 1)) {
    const sign = line.charAt(0);
    if (sign !== "+" && sign !== "-" && sign !== " ") continue;
    if (sign !== "+") before += 1;
    if (sign !== "-") now += 1;
    lines.push({ sign, number: sign === "-" ? before : now, text: line.slice(1) });
  }
  const count = (sign: string) => lines.filter((line) => line.sign === sign).length;
  return {
    path: HEAD.exec(`diff --git ${head}`)?.[1] ?? "",
    state: isNew ? "new" : isRemoved ? "removed" : "changed",
    added: count("+"),
    removed: count("-"),
    lines,
  };
}

/** `before` and `now` in a sample stand for the two commits. */
function codeOf(folder: string): RepositoryFile[] {
  if (!existsSync(join(folder, "now"))) return [];
  const how = ["diff", "--no-index", "--no-color", "--no-renames", "--no-ext-diff", "-U100000"];
  let text = "";
  try {
    execFileSync("git", [...how, "before", "now"], { cwd: folder, stdio: "pipe" });
  } catch (error) {
    // Git says 1 where there is a difference.
    text = String((error as { stdout: Buffer }).stdout);
  }
  const changed = text
    .split(/^diff --git /m)
    .slice(1)
    .map(readFile);
  const unchanged = readdirSync(join(folder, "now"), { recursive: true, encoding: "utf8" })
    .filter((path) => statSync(join(folder, "now", path)).isFile())
    .filter((path) => !changed.some((file) => file.path === path))
    .map((path): RepositoryFile => {
      const lines = readFileSync(join(folder, "now", path), "utf8")
        .replace(/\n$/, "")
        .split("\n");
      return {
        path,
        state: "unchanged",
        added: 0,
        removed: 0,
        lines: lines.map((text, index) => ({ sign: " ", number: index + 1, text })),
      };
    });
  return [...changed, ...unchanged];
}

type Written = Omit<Thing, "versions" | "from" | "name"> &
  Partial<Version> & { from?: string; versions?: Partial<Version>[] };

/** A thing as an agent writes it, made as tidy as the server makes it. */
export function tidy({
  kind,
  name = "",
  from = "",
  versions,
  lines,
  draw,
  ...only
}: Written): Thing {
  const all = versions ?? [only];
  return {
    kind,
    name,
    from,
    versions: all.map((one) => ({ name: "", ...one, points: { ...only.points, ...one.points } })),
    ...(lines && { lines }),
    ...(draw && { draw }),
  };
}

export const sampleNames = (): string[] =>
  readdirSync(SAMPLES).filter((name) => existsSync(join(SAMPLES, name, "walkthrough.json")));

export function readSample(name: string): Bench {
  const folder = join(SAMPLES, name);
  const { stops } = JSON.parse(readFileSync(join(folder, "walkthrough.json"), "utf8")) as {
    stops: { title: string; words: string; show: Written[] }[];
  };
  const beside = readdirSync(folder).filter((file) => statSync(join(folder, file)).isFile());
  return {
    stops: stops.map(({ title, words, show }) => ({ title, words, show: show.map(tidy) })),
    code: codeOf(folder),
    files: Object.fromEntries(beside.map((file) => [file, readFileSync(join(folder, file))])),
  };
}
