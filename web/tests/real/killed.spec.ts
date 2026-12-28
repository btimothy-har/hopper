import { type ChildProcess, spawn } from "node:child_process";
import { existsSync } from "node:fs";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { expect, test } from "@playwright/test";
import { CORE, ownId, withDescendants } from "./hopper";

function runs(pid: number): boolean {
  try {
    return process.kill(pid, 0);
  } catch {
    return false;
  }
}

/**
 * Kills a process, or a group as minus its id. One that is gone by now is what was wanted: it may end between any look
 * and the signal. Of a group whose members have all ended but are not collected yet, macOS says `EPERM`.
 */
function end(pid: number): void {
  ownId(Math.abs(pid));
  try {
    process.kill(pid, "SIGKILL");
  } catch (why) {
    const { code } = why as NodeJS.ErrnoException;
    if (code !== "ESRCH" && !(pid < 0 && code === "EPERM")) throw why;
  }
}

function kill(pids: number[]): void {
  for (const pid of pids.filter(runs)) end(pid);
}

/** Ends the group of a run that may still be alive. */
function endRun(run: ChildProcess): void {
  // Without an id there is no run, and `-0` would be the group of this test.
  if (run.pid && run.exitCode === null && run.signalCode === null) end(-run.pid);
}

/** Starts a run of the tests in this file of `killed`, in a process group of its own. */
function start(file: string, folder: string, env: NodeJS.ProcessEnv = {}): ChildProcess {
  const playwright = join(import.meta.dirname, "../../node_modules/@playwright/test/cli.js");
  const config = join(import.meta.dirname, "killed/playwright.config.ts");
  return spawn(process.execPath, [playwright, "test", "--config", config, file], {
    env: { ...process.env, HOPPER_TEST_FOLDER: folder, ...env },
    // The run ends when its input closes, so nothing is written to it.
    stdio: ["pipe", "ignore", "inherit"],
    detached: true,
  });
}

/** pnpm does this to the other checks as soon as one has failed, and some time limits do it too. */
test("a run that is killed leaves no process and no folder", async () => {
  test.skip(!CORE, "HOPPER_TEST_CORE does not name a program that keeps terminals");
  // A whole run has to start in it, beside all the others.
  test.setTimeout(120_000);
  const folder = await mkdtemp(join(tmpdir(), "hopper-killed-"));
  const run = start("run.ts", folder);
  const ended = new Promise((done) => run.once("exit", done));
  let pids: number[] = [];
  try {
    const started = join(folder, "started");
    await expect.poll(() => existsSync(started), { timeout: 90_000 }).toBe(true);
    const own: { folders: string[]; pids: number[] } = JSON.parse(await readFile(started, "utf8"));
    pids = own.pids;
    // The core, what holds its terminals, the agent's program in one of them, its engine, and the server.
    expect(pids.filter(runs).length).toBeGreaterThanOrEqual(5);

    // Some end the process group, and others every descendant.
    const descendants = await withDescendants([ownId(run.pid)]);
    process.kill(-ownId(run.pid), "SIGKILL");
    kill(descendants);
    await ended;
    const left = () => ({ pids: pids.filter(runs), folders: own.folders.filter(existsSync) });
    await expect.poll(left, { timeout: 15_000 }).toEqual({ pids: [], folders: [] });
  } finally {
    // A failure leaves nothing behind either.
    endRun(run);
    kill(pids);
    await rm(folder, { recursive: true, force: true });
  }
});

test("a run that is killed leaves no browser, not even one that would go on", async () => {
  const folder = await mkdtemp(join(tmpdir(), "hopper-killed-"));
  const browser = join(folder, "browser");
  const started = join(folder, "started");
  // It never reads what the test says, and so does not notice that nobody is there.
  const script = `#!/bin/sh\necho $$ >"${started}.new"\nmv "${started}.new" "${started}"\nexec sleep 300\n`;
  await writeFile(browser, script, { mode: 0o755 });
  // The killed run cannot remove the browser's profile, so that one is in the folder that goes with this test.
  const run = start("browser.ts", folder, { HOPPER_TEST_BROWSER: browser, TMPDIR: folder });
  let pids: number[] = [];
  try {
    await expect.poll(() => existsSync(started), { timeout: 40_000 }).toBe(true);
    pids = [ownId(Number(await readFile(started, "utf8")))];
    expect(pids.filter(runs)).toEqual(pids);

    process.kill(-ownId(run.pid), "SIGKILL");
    await expect.poll(() => pids.filter(runs), { timeout: 15_000 }).toEqual([]);
  } finally {
    endRun(run);
    kill(pids);
    await rm(folder, { recursive: true, force: true });
  }
});
