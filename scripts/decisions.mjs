// The decisions in references/decisions. `node scripts/decisions.mjs` writes the index in their README, and
// `node scripts/decisions.mjs check` says what is wrong with them and fails. A folder after either is the repository.

import { execFileSync } from "node:child_process";
import { existsSync, lstatSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const FOLDER = "references/decisions";
const STATUSES = ["active", "superseded", "retired"];
const LISTS = ["areas", "supersedes", "amends", "amended_by"];
const FIELDS = ["status", ...LISTS, "superseded_by"];
/** Each link has its way back. */
const BACK = [
  ["supersedes", "superseded_by"],
  ["superseded_by", "supersedes"],
  ["amends", "amended_by"],
  ["amended_by", "amends"],
];
const [START, END] = ["<!-- index:start -->", "<!-- index:end -->"];
/** What names decisions in words, also over the end of a line in a comment. */
const GAP = String.raw`(?:[ \t]|\n[ \t]*(?:\/\/[\/!]?|#|\*)?[ \t]*)+`;
const NUMBER = String.raw`\d+(?![\d.]*\d)`;
const NAMED = new RegExp(
  String.raw`\bdecisions?${GAP}${NUMBER}(?:(?:,(?:${GAP})?|${GAP}and${GAP}|${GAP}or${GAP})${NUMBER})*`,
  "gi",
);
/** Its made-up decisions are not there to be found. */
const NOT_READ = ["scripts/decisions.test.mjs"];

/** The front matter of a file as an object, and what is wrong with how it is written. */
function frontMatter(text) {
  const found = /^---\n([\s\S]*?)\n---\n/.exec(text);
  if (!found) return { fields: null, faults: ["has no front matter"] };
  const fields = {};
  const faults = [];
  for (const line of found[1].split("\n")) {
    const [, name, value] = /^([a-z_]+): (.+)$/.exec(line) ?? [];
    if (!name) {
      faults.push(`has a line of front matter that is not \`field: value\`: ${line}`);
    } else if (!FIELDS.includes(name)) {
      faults.push(`has the unknown field ${name}`);
    } else if (name in fields) {
      faults.push(`has ${name} twice`);
    } else if (name === "status") {
      if (!STATUSES.includes(value)) faults.push(`has the unknown status ${value}`);
      fields[name] = value;
    } else if (name === "superseded_by") {
      if (!/^[1-9]\d*$/.test(value)) faults.push(`has a ${name} that is not one number`);
      else fields[name] = [Number(value)];
    } else {
      const item = name === "areas" ? "[\\w./-]+" : "[1-9]\\d*";
      if (!new RegExp(`^\\[${item}(, ${item})*\\]$`).test(value)) {
        faults.push(`has ${name} that is not a list such as [a, b] with something in it`);
      } else {
        const items = value.slice(1, -1).split(", ");
        fields[name] = name === "areas" ? items : items.map(Number);
      }
    }
  }
  if (!("status" in fields)) faults.push("has no status");
  return { fields, faults };
}

/** Every decision of the folder by its number, and what is wrong with a file by itself. */
export function read(root) {
  const decisions = new Map();
  const faults = [];
  for (const name of readdirSync(join(root, FOLDER)).sort()) {
    if (name === "README.md") continue;
    const file = `${FOLDER}/${name}`;
    const number = Number(/^(\d{3})-[a-z0-9-]+\.md$/.exec(name)?.[1]);
    if (!number) {
      faults.push(`${file} is not named NNN-short-title.md`);
      continue;
    }
    if (decisions.has(number)) {
      faults.push(`${file} has the number of ${decisions.get(number).name}`);
      continue;
    }
    const text = readFileSync(join(root, file), "utf8");
    const { fields, faults: wrong } = frontMatter(text);
    faults.push(...wrong.map((fault) => `${file} ${fault}`));
    const [, headed, title] = /^## (\d+)\. (.+)$/m.exec(text) ?? [];
    if (Number(headed) !== number) faults.push(`${file} has no heading \`## ${number}. Title\``);
    decisions.set(number, { number, name, title: title ?? name, fields: fields ?? {} });
  }
  return { decisions, faults };
}

/** What is wrong between the files: links, areas and what a status asks for. */
function between(root, decisions) {
  const faults = [];
  for (const { number, name, fields } of decisions.values()) {
    const file = `${FOLDER}/${name}`;
    for (const area of fields.areas ?? []) {
      if (!existsSync(join(root, area))) faults.push(`${file} names the area ${area}, which is not there`);
    }
    if ((fields.status === "superseded") !== "superseded_by" in fields) {
      faults.push(`${file}: superseded_by goes with the status superseded, and with no other`);
    }
    for (const [field, back] of BACK) {
      for (const other of fields[field] ?? []) {
        const linked = decisions.get(other);
        if (!linked) faults.push(`${file} has ${field} ${other}, which is not there`);
        else if (!linked.fields[back]?.includes(number)) {
          faults.push(`${file} has ${field} ${other}, but ${linked.name} has no ${back} ${number}`);
        }
      }
    }
  }
  return faults;
}

/** Whether there is a file here to read. A path that cannot be looked at, such as one below a file, has none. */
function isFile(path) {
  try {
    return lstatSync(path).isFile();
  } catch {
    return false;
  }
}

/** Every "decision N" in the repository that has no file. */
function named(root, decisions) {
  const listed = execFileSync("git", ["ls-files", "-coz", "--exclude-standard", "--deduplicate"], {
    cwd: root,
    encoding: "utf8",
    maxBuffer: 1 << 26,
  });
  const faults = [];
  for (const file of listed.split("\0")) {
    if (!file || NOT_READ.includes(file)) continue;
    // A repository inside this one is listed as a folder, a link may lead to one, and a deleted file is listed too.
    if (!isFile(join(root, file))) continue;
    const text = readFileSync(join(root, file), "utf8");
    if (text.includes("\0")) continue;
    for (const found of text.matchAll(NAMED)) {
      const line = text.slice(0, found.index).split("\n").length;
      for (const number of found[0].match(/\d+/g).map(Number)) {
        if (!decisions.has(number)) {
          faults.push(`${file}:${line} names decision ${number}, which is not there`);
        }
      }
    }
  }
  return faults;
}

/** The index: what is active by area, then what no longer holds. */
export function index(decisions) {
  const line = ({ number, title, name }) => `- ${number}. [${title}](${name})`;
  const all = [...decisions.values()].sort((a, b) => a.number - b.number);
  const active = all.filter(({ fields }) => fields.status === "active");
  const areas = [...new Set(active.flatMap(({ fields }) => fields.areas ?? []))].sort();
  const parts = areas.map((area) => [
    `### ${area}`,
    active.filter(({ fields }) => fields.areas?.includes(area)).map(line),
  ]);
  const unplaced = active.filter(({ fields }) => !fields.areas);
  if (unplaced.length) parts.push(["### No one area", unplaced.map(line)]);
  for (const [status, heading] of [
    ["superseded", "## Superseded"],
    ["retired", "## Retired"],
  ]) {
    const gone = all.filter(({ fields }) => fields.status === status);
    if (gone.length) parts.push([heading, gone.map(line)]);
  }
  return ["## Active, by area", ...parts.map(([heading, lines]) => `${heading}\n\n${lines.join("\n")}`)]
    .join("\n\n");
}

/** The README with this index between its two marks, or null where it has no such marks. */
function indexed(readme, decisions) {
  const [from, to] = [readme.indexOf(START), readme.indexOf(END)];
  if (from < 0 || to < from) return null;
  return `${readme.slice(0, from + START.length)}\n\n${index(decisions)}\n\n${readme.slice(to)}`;
}

/** Everything that is wrong, a line for each. */
export function check(root) {
  const { decisions, faults } = read(root);
  const readme = readFileSync(join(root, FOLDER, "README.md"), "utf8");
  const current = indexed(readme, decisions);
  if (current === null) faults.push(`${FOLDER}/README.md has no marks for the index`);
  else if (current !== readme) {
    faults.push(`${FOLDER}/README.md has a stale index: run \`node scripts/decisions.mjs\``);
  }
  return [...faults, ...between(root, decisions), ...named(root, decisions)];
}

function write(root) {
  const { decisions, faults } = read(root);
  // An index of files that cannot be read would leave some out without a word.
  if (faults.length) return faults;
  const path = join(root, FOLDER, "README.md");
  const made = indexed(readFileSync(path, "utf8"), decisions);
  if (made === null) return [`${FOLDER}/README.md has no marks for the index`];
  writeFileSync(path, made);
  return [];
}

if (resolve(process.argv[1] ?? "") === fileURLToPath(import.meta.url)) {
  const [first, second] = process.argv.slice(2);
  const checks = first === "check";
  const root = resolve((checks ? second : first) ?? fileURLToPath(new URL("..", import.meta.url)));
  const faults = checks ? check(root) : write(root);
  if (faults.length) {
    console.error(faults.join("\n"));
    process.exitCode = 1;
  } else {
    console.log(checks ? "decisions: ok" : "decisions: the index is written");
  }
}
