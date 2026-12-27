import type { ChildProcess } from "node:child_process";
import { mkdir, mkdtemp, realpath, rm, symlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test as base, expect } from "@playwright/test";
import { Apart, check, checkPort } from "./apart";
import { withDescendants } from "./hopper";

/** A folder with what is the test's in `own`, and what is the person's in `theirs`. */
const test = base.extend<{ folder: string }>({
  // biome-ignore lint/correctness/noEmptyPattern: Playwright reads the names from it.
  folder: async ({}, use) => {
    const folder = await realpath(await mkdtemp(join(tmpdir(), "hopper-apart-")));
    await mkdir(join(folder, "own/config"), { recursive: true });
    await mkdir(join(folder, "theirs"));
    await symlink(join(folder, "theirs"), join(folder, "own/link"));
    await use(folder);
    await rm(folder, { recursive: true, force: true });
  },
});

/** What a program prints that was started and not waited for, as the server is. */
async function printed(child: ChildProcess): Promise<string> {
  let all = "";
  for await (const some of child.stdout ?? []) all += some;
  return all.trim();
}

/** As one of Hopper's, since it is not where the system has its programs. */
async function environmentAsHopper(folder: string): Promise<string> {
  const program = join(folder, "own/env");
  await symlink("/usr/bin/env", program);
  return program;
}

test("a program inherits nothing, and all its places are the test's", async ({ folder }) => {
  const own = join(folder, "own");
  await writeFile(join(own, "config/settings.json"), JSON.stringify({ port: 0 }));
  const program = await environmentAsHopper(folder);
  const apart = await Apart.make(own, false);
  try {
    const start = apart.start(program, [], { stdio: ["ignore", "pipe", "inherit"] });
    for (const said of [await start.then(printed), await apart.run(program, [])]) {
      const names = said.split("\n").map((line) => line.split("=")[0]);
      // macOS adds this one to every program.
      const inherited = names.filter((name) => name !== "__CF_USER_TEXT_ENCODING");
      expect(inherited.sort()).toEqual(Object.keys(apart.env).sort());
    }
    await check(apart.env, [own, apart.folder]);
    expect(() => Object.assign(apart.env, { HOME: folder })).toThrow("read only");
  } finally {
    await rm(apart.folder, { recursive: true, force: true });
  }
});

test("a program that would reach the person is not made", async ({ folder }) => {
  const theirs = join(folder, "theirs");
  for (const more of [{ HOME: theirs }, { HOPPER_HOME: theirs }, { HC_TERMINAL_ID: "one" }]) {
    const refused = Apart.make(join(folder, "own"), false, more);
    await expect(refused).rejects.toThrow("this test could reach what is the person's");
  }
  const elsewhere = Apart.make(import.meta.dirname, false);
  await expect(elsewhere).rejects.toThrow("has to be in the folder for temporary files");
});

test("an environment that leads to the person is refused", async ({ folder }) => {
  const own = join(folder, "own");
  const good = {
    HOPPER_HOME: own,
    HOME: own,
    XDG_STATE_HOME: own,
    XDG_RUNTIME_DIR: own,
    SHELL: "/bin/sh",
    HC_SESSION: "t",
  };
  await check(good, [own]);
  const places = ["HOPPER_HOME", "HOME", "XDG_STATE_HOME", "XDG_RUNTIME_DIR"];
  const ways: [string, string | undefined][] = [
    ...places.flatMap((name) =>
      [undefined, join(folder, "theirs"), join(own, "link"), `${own}/../theirs`, "own"].map(
        (value): [string, string | undefined] => [name, value],
      ),
    ),
    ["SHELL", undefined],
    ["HC_SESSION", undefined],
    ["HC_SESSION", "default"],
    ["HC_SESSION", "../default"],
    ["HC_SOCKET", join(own, "core.sock")],
    ["HC_TERMINAL_ID", "one"],
  ];
  for (const [name, value] of ways) {
    const refused = check({ ...good, [name]: value }, [own]);
    await expect(refused, `${name}=${value}`).rejects.toThrow(`the person's: ${name} is`);
  }
});

test("a server that would take the usual port is refused", async ({ folder }) => {
  const own = join(folder, "own");
  const refused = "could take port 7430";
  await expect(checkPort(own)).rejects.toThrow(refused);
  for (const settings of [{}, { hosts: [] }, { port: 7430 }]) {
    await writeFile(join(own, "config/settings.json"), JSON.stringify(settings));
    await expect(checkPort(own)).rejects.toThrow(refused);
  }
  const apart = await Apart.make(own, false);
  try {
    const program = await environmentAsHopper(folder);
    await expect(apart.start(program, [])).rejects.toThrow(refused);
    await expect(apart.run(program, [])).rejects.toThrow(refused);
    // Nor is it one of the system's because its path begins there.
    await expect(apart.run(`/usr/bin/../..${program}`, [])).rejects.toThrow(refused);
    await writeFile(join(own, "config/settings.json"), JSON.stringify({ port: 7000 }));
    await checkPort(own);
    expect(await apart.run(program, [])).toContain(`HOPPER_HOME=${own}`);
  } finally {
    await rm(apart.folder, { recursive: true, force: true });
  }
});

// What comes of it is killed by some. Nothing here is.
test("only what is below a process of the test's own is listed", async () => {
  // `launchd`, or `init`, is 1 and the parent of all, and 0 is its parent.
  for (const id of [0, 1, -1, Number.NaN, 1.5]) {
    const refused = withDescendants([process.pid, id]);
    await expect(refused, `${id}`).rejects.toThrow("not the id of a process of the test's own");
  }
  expect(await withDescendants([process.pid])).toContain(process.pid);
});
