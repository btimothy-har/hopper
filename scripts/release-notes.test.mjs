import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { notes } from "./release-notes.mjs";

const script = fileURLToPath(new URL("release-notes.mjs", import.meta.url));
const repository = fileURLToPath(new URL("..", import.meta.url));

/** Runs the script on a repository that has these notes for 1.2.3, or none. It is removed after the test. */
function run(t, text, version = "1.2.3") {
  const root = mkdtempSync(join(tmpdir(), "release-notes-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  mkdirSync(join(root, "docs/releases"), { recursive: true });
  if (text !== undefined) writeFileSync(join(root, "docs/releases/1.2.3.md"), text);
  return spawnSync(process.execPath, [script, version, root], { encoding: "utf8" });
}

test("the notes are the file as it is, to its last byte", (t) => {
  const text = "What it does.\r\n\n## Install or upgrade\n\n`$REPO` \\` é\n\nno newline at the end";
  const ran = run(t, text);
  assert.equal(ran.status, 0, ran.stderr);
  assert.equal(ran.stdout, text);
});

test("a version without its file fails, and names it", (t) => {
  const ran = run(t);
  assert.equal(ran.status, 1);
  assert.equal(ran.stdout, "");
  assert.match(ran.stderr, /docs\/releases\/1\.2\.3\.md is not there.*references\/releasing\.md/);
});

test("notes that do not say how to install fail", (t) => {
  for (const text of ["What it does.\n", "### Install or upgrade\n", "Read ## Install or upgrade\n"]) {
    const ran = run(t, text);
    assert.equal(ran.status, 1, text);
    assert.equal(ran.stdout, "");
    assert.match(ran.stderr, /docs\/releases\/1\.2\.3\.md has no heading "## Install or upgrade"/);
  }
});

test("only a version names a file", (t) => {
  for (const version of ["", "v1.2.3", "1.2", "../1.2.3"]) {
    const ran = run(t, "## Install or upgrade\n", version);
    assert.equal(ran.status, 1, version);
    assert.match(ran.stderr, /three numbers/);
  }
});

test("every file of notes here can go out", () => {
  const files = readdirSync(join(repository, "docs/releases")).filter((name) => name.endsWith(".md"));
  assert.ok(files.length > 0);
  for (const file of files) notes(repository, file.slice(0, -3));
});

test("the section to copy into new notes is one that can go out", () => {
  const releasing = readFileSync(join(repository, "references/releasing.md"), "utf8");
  const copied = /^````markdown\n(## Install or upgrade\n[\s\S]*?)^````$/m.exec(releasing)?.[1];
  assert.ok(copied, "references/releasing.md has the section in a fence of four backticks");
  assert.ok(readFileSync(join(repository, "docs/releases/0.2.1.md"), "utf8").endsWith(copied));
});
