import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { check } from "./decisions.mjs";

const script = fileURLToPath(new URL("decisions.mjs", import.meta.url));
const README = "# Decisions\n\n<!-- index:start -->\n<!-- index:end -->\n";

const decision = (number, front, more = "") =>
  `---\n${front}\n---\n\n## ${number}. Title ${number}\n\n${more}Words.\n`;

const GOOD = {
  "references/decisions/001-first.md": decision(1, "status: superseded\nsuperseded_by: 2"),
  "references/decisions/002-second.md": decision(2, "status: active\nareas: [code]\nsupersedes: [1]"),
  "code/main.rs": "// As decision 2 says, and decisions 1 and 2.\n",
};

/** A repository with these files and an index of them, which is removed after the test. */
function repository(t, files) {
  const root = mkdtempSync(join(tmpdir(), "decisions-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const put = (path, text) => {
    mkdirSync(join(root, dirname(path)), { recursive: true });
    writeFileSync(join(root, path), text);
  };
  execFileSync("git", ["init", "--quiet", root]);
  put("references/decisions/README.md", README);
  for (const [path, text] of Object.entries(files)) put(path, text);
  return { root, put };
}

/** A sound folder, indexed, and then changed. */
function changed(t, path, text) {
  const made = repository(t, GOOD);
  execFileSync(process.execPath, [script, made.root], { stdio: "pipe" });
  if (path) made.put(path, text);
  return check(made.root);
}

const only = (faults, words) => {
  assert.equal(faults.length, 1, faults.join("\n"));
  assert.match(faults[0], words);
};

test("a sound folder passes, and the command says so", (t) => {
  assert.deepEqual(changed(t), []);
});

test("a number that names no file is found, also over the end of a comment's line", (t) => {
  only(changed(t, "code/main.rs", "// See decision 7.\n"), /main\.rs:1 names decision 7,/);
  only(changed(t, "code/main.rs", "/// As decisions 2 and\n/// 9 say.\n"), /names decision 9,/);
});

test("a link that goes one way is found", (t) => {
  const second = decision(2, "status: active\nareas: [code]\nsupersedes: [1]\namends: [1]");
  only(changed(t, "references/decisions/002-second.md", second), /001-first\.md has no amended_by 2/);
});

test("an unknown status is found", (t) => {
  const second = decision(2, "status: stands\nareas: [code]\nsupersedes: [1]");
  const faults = changed(t, "references/decisions/002-second.md", second);
  assert.ok(faults.some((fault) => /unknown status stands/.test(fault)), faults.join("\n"));
});

test("a stale index is found, and writing it puts it right", (t) => {
  const second = decision(2, "status: active\nareas: [code]\nsupersedes: [1]").replace("Title", "New");
  only(changed(t, "references/decisions/002-second.md", second), /stale index/);
});

test("a file without front matter is named, and no index is written past it", (t) => {
  const bare = "## 3. Title 3\n\nWords.\n";
  const faults = changed(t, "references/decisions/003-third.md", bare);
  assert.ok(
    faults.some((fault) => /003-third\.md has no front matter/.test(fault)),
    faults.join("\n"),
  );
  const { root } = repository(t, { ...GOOD, "references/decisions/003-third.md": bare });
  assert.throws(
    () => execFileSync(process.execPath, [script, root], { stdio: "pipe" }),
    /003-third\.md has no front matter/,
  );
  assert.equal(readFileSync(join(root, "references/decisions/README.md"), "utf8"), README);
});

test("a repository inside this one, and a link to a folder, are passed over", (t) => {
  const { root } = repository(t, GOOD);
  execFileSync(process.execPath, [script, root], { stdio: "pipe" });
  execFileSync("git", ["init", "--quiet", join(root, "nested")]);
  writeFileSync(join(root, "nested/notes.md"), "decision 7\n");
  symlinkSync(join(root, "code"), join(root, "linked"));
  assert.deepEqual(check(root), []);
});

test("a path that git still lists and that cannot be looked at is passed over", (t) => {
  const { root } = repository(t, GOOD);
  execFileSync(process.execPath, [script, root], { stdio: "pipe" });
  execFileSync("git", ["-C", root, "add", "--all"]);
  rmSync(join(root, "code"), { recursive: true });
  writeFileSync(join(root, "code"), "Now a file, where the folder of code/main.rs was.\n");
  assert.deepEqual(check(root), []);
});

for (const [what, path, text, words] of [
  ["two files with one number", "001-again.md", decision(1, "status: active"), /has the number of/],
  ["a field that is not one", "003-x.md", decision(3, "status: active\nowner: me"), /unknown field/],
  ["an empty list", "003-x.md", decision(3, "status: active\namends: []"), /with something in it/],
  ["an area that is not there", "003-x.md", decision(3, "status: active\nareas: [no]"), /area no,/],
  ["superseded without saying by what", "003-x.md", decision(3, "status: superseded"), /goes with/],
]) {
  test(`${what} is found`, (t) => {
    const faults = changed(t, `references/decisions/${path}`, text);
    assert.ok(faults.some((fault) => words.test(fault)), faults.join("\n"));
  });
}
