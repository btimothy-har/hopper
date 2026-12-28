// The script in a folder of its own, with a cargo that builds nothing and names small shell scripts as test programs.

import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { chmodSync, cpSync, mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";

/** Runs it on programs as `[kind, name, script]`, and one that is no test, which `$BUILT` names. */
function run(t, programs, { build = "exit 0", documentation = "exit 0" } = {}) {
  const root = realpathSync(mkdtempSync(join(tmpdir(), "side-by-side-")));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const executable = (path, script) => {
    writeFileSync(join(root, path), `#!/bin/sh\n${script}\n`);
    chmodSync(join(root, path), 0o755);
    return join(root, path);
  };
  for (const folder of ["bin", "crate", "scripts"]) mkdirSync(join(root, folder));
  for (const name of ["test-side-by-side.sh", "no-cargo"]) {
    cpSync(join(import.meta.dirname, name), join(root, "scripts", name), { recursive: true });
  }
  const artifact = ([kind, name, script], index) =>
    JSON.stringify({
      reason: "compiler-artifact",
      profile: { test: kind !== "example" },
      target: { kind: [kind], name },
      manifest_path: join(root, "crate/Cargo.toml"),
      executable: executable(`crate/${index}-${name}`, script),
    });
  const example = join(root, `crate/${programs.length}-engine`);
  const lines = [...programs, ["example", "engine", "exit 0"]].map(artifact);
  writeFileSync(join(root, "built.json"), `${lines.join("\n")}\n{"reason":"build-finished"}\n`);
  const says = `*--no-run*) cat ${root}/built.json; ${build} ;; *--doc*) ${documentation} ;;`;
  executable("bin/cargo", `case "$*" in ${says} esac`);
  const env = { ...process.env, PATH: `${root}/bin:${process.env.PATH}`, BUILT: example };
  const { status, stdout, stderr } = spawnSync(join(root, "scripts/test-side-by-side.sh"), { env, encoding: "utf8" });
  return { status, stdout, stderr, root };
}

test("each program runs once in its group, in the folder of its package", (t) => {
  const says = 'echo "$(basename "$0") in $PWD, $HOPPER_TEST_ALL_BUILT"';
  const names = [
    ["test", "binary"],
    ["test", "fake"],
    ["test", "real_core"],
    ["test", "new_one"],
    ["lib", "hopper"],
    ["bin", "hopper"],
  ];
  const { status, stdout, stderr, root } = run(t, names.map((name) => [...name, says]));
  assert.equal(status, 0, stderr);
  const ran = stdout.split("\n").filter((line) => line.includes(" in /"));
  const groups = ["binary", "core", "core", "rest", "units", "units"];
  const expected = names.map(([, name], index) => `${groups[index]}| ${index}-${name} in ${root}/crate, 1`);
  assert.deepEqual(ran.sort(), expected.sort());
});

test("a cargo that a test calls by name or by CARGO only fails, and says why", (t) => {
  const { status, stdout } = run(t, [["test", "binary", 'cargo build one; "$CARGO" build two; exit 0']]);
  assert.equal(status, 0);
  assert.match(stdout, /binary\| cargo does not run beside tests: .*\(cargo build one\)/);
  assert.match(stdout, /binary\| cargo does not run beside tests: .*\(cargo build two\)/);
});

test("a failure names its group, and the other tests still run", (t) => {
  const { status, stdout, stderr } = run(
    t,
    [["test", "a", "exit 1"], ["test", "b", "echo b ran"], ["lib", "c", "echo c ran"]],
    { documentation: 'echo "documentation: $*"; exit 1' },
  );
  assert.equal(status, 1);
  assert.match(stderr, /Tests failed in: documentation, rest\./);
  // Without this, cargo leaves out the crates after the first that fails.
  assert.match(stdout, /documentation: .*--no-fail-fast/);
  assert.match(stdout, /rest\| b ran/);
  assert.match(stdout, /units\| c ran/);
});

test("a built program that is put there anew while tests run fails the whole and is named", (t) => {
  const anew = 'cp "$BUILT" "$BUILT.new" && mv "$BUILT.new" "$BUILT"';
  const { status, stderr } = run(t, [["test", "binary", anew]]);
  assert.equal(status, 1);
  assert.match(stderr, /took these away from them for a moment:\n {2}\/.*\/crate\/1-engine\n/);
  assert.match(stderr, /Tests failed in: what was built\./);
});

test("a build that fails runs no test", (t) => {
  const { status, stdout } = run(t, [["test", "binary", "echo ran"]], { build: "exit 1" });
  assert.notEqual(status, 0);
  assert.doesNotMatch(stdout, /ran/);
});
