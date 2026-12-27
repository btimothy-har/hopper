import { type ChildProcess, type SpawnOptions, spawn } from "node:child_process";
import {
  access,
  constants,
  mkdir,
  mkdtemp,
  readFile,
  realpath,
  rm,
  symlink,
  writeFile,
} from "node:fs/promises";
import { tmpdir } from "node:os";
import { delimiter, isAbsolute, join, sep } from "node:path";
import type { Readable } from "node:stream";

/** What the server listens on when nobody says a port, and so what the person's own one does. */
const USUAL_PORT = 7430;

/** The program that keeps terminals, for the tests in which agents really run. Without it they skip themselves. */
export const CORE = process.env.HOPPER_TEST_CORE;

/** A test says nothing else about how its program starts, least of all the environment. */
type Streams = Pick<SpawnOptions, "stdio" | "detached">;

const HOW = "Take the environment from `Apart` in web/tests/real/apart.ts";

/** Whether this folder is one of the others or in one, wherever links lead. One that is not there is in none. */
async function isInside(path: string, folders: string[]): Promise<boolean> {
  const real = isAbsolute(path) ? await realpath(path).catch(() => null) : null;
  return folders.some((own) => real === own || real?.startsWith(own + sep));
}

/** Throws when programs with these variables could reach what is the person's. The folders are real paths. */
export async function check(env: NodeJS.ProcessEnv, folders: string[]): Promise<void> {
  const refuse = (what: string) => {
    throw new Error(`this test could reach what is the person's: ${what}. ${HOW}`);
  };
  for (const name of ["HOPPER_HOME", "HOME", "XDG_STATE_HOME", "XDG_RUNTIME_DIR"]) {
    if (!(await isInside(env[name] ?? "", folders)))
      refuse(`${name} is missing or outside of the test's folders`);
  }
  for (const name of ["SHELL", "HC_SESSION"]) if (!env[name]) refuse(`${name} is missing`);
  if (/^default$|\//.test(env.HC_SESSION ?? ""))
    refuse("HC_SESSION is not a name of the test's own");
  const others = Object.keys(env).filter((name) => /^HC_(?!SESSION$)/.test(name));
  if (others[0]) refuse(`${others[0]} is about a core or a terminal that is not the test's`);
}

/** Throws when a server with this home would listen where the person's own one does. */
export async function checkPort(home: string): Promise<void> {
  const text = await readFile(join(home, "config/settings.json"), "utf8").catch(() => "{}");
  const { port } = JSON.parse(text);
  if (typeof port === "number" && port !== USUAL_PORT) return;
  throw new Error(
    `this test's server could take port ${USUAL_PORT}, which is the person's: ` +
      `write another "port" into its settings first`,
  );
}

/** Where a program is that the person finds by its name. */
async function onThePath(name: string): Promise<string | undefined> {
  for (const folder of (process.env.PATH ?? "").split(delimiter)) {
    const program = join(folder, name);
    const isThere = await access(program, constants.X_OK).then(
      () => true,
      () => false,
    );
    if (isThere) return program;
  }
  return undefined;
}

/**
 * The environment of a test's programs, and the one way to start them. They inherit nothing, since Hopper and the core
 * follow what they inherit and fall back to what the person has. `make layout` sees to it that no test starts one in
 * another way.
 */
export class Apart {
  private constructor(
    /** Where the programs work, and all that is not Hopper's own. */
    readonly folder: string,
    readonly env: Readonly<NodeJS.ProcessEnv>,
  ) {}

  /**
   * `home` is where Hopper keeps its files, in a folder that the test made for it. With `hasCore`, the person's `PATH`
   * is there, which has the core's program on it. Without, there are git and the system. `more` is laid over the rest.
   */
  static async make(home: string, hasCore: boolean, more: NodeJS.ProcessEnv = {}): Promise<Apart> {
    if (!(await isInside(home, [await realpath(tmpdir())])))
      throw new Error(`a test's home has to be in the folder for temporary files. ${HOW}`);
    // Short, because the path of a socket may have 103 bytes on macOS.
    const folder = await realpath(await mkdtemp(join(tmpdir(), "hw-")));
    const env: NodeJS.ProcessEnv = {
      PATH: hasCore ? process.env.PATH : `${join(folder, "tools")}:/usr/bin:/bin`,
      SHELL: "/bin/sh",
      HC_SESSION: "t",
      HOPPER_HOME: home,
    };
    const places = {
      HOME: "h",
      TMPDIR: "t",
      XDG_STATE_HOME: "s",
      XDG_CONFIG_HOME: "c",
      XDG_DATA_HOME: "d",
      XDG_CACHE_HOME: "e",
      XDG_RUNTIME_DIR: "r",
    };
    for (const [name, sub] of Object.entries(places)) {
      env[name] = join(folder, sub);
      await mkdir(join(folder, sub));
    }
    if (!hasCore) {
      await mkdir(join(folder, "tools"));
      const git = await onThePath("git");
      if (git) await symlink(git, join(folder, "tools/git"));
      // The server starts what keeps terminals from the login shell's `PATH`.
      await writeFile(join(folder, "h/.profile"), `PATH='${env.PATH}'\n`);
    }
    Object.assign(env, more);
    try {
      await check(env, [folder, home]);
    } catch (why) {
      await rm(folder, { recursive: true, force: true });
      throw why;
    }
    // What was checked stays as it is.
    return new Apart(folder, Object.freeze(env));
  }

  /** Whatever is not the system's or the core is Hopper, which needs a port of its own in its settings. */
  async start(program: string, args: string[], options: Streams = {}): Promise<ChildProcess> {
    const isHopper = program !== CORE && !/^(\/usr)?\/bin\/[^/]+$/.test(program);
    if (isHopper) await checkPort(this.env.HOPPER_HOME ?? "");
    const { stdio, detached } = options;
    return spawn(program, args, { stdio, detached, cwd: this.folder, env: this.env });
  }

  /** What the program prints. */
  async run(program: string, args: string[]): Promise<string> {
    const child = await this.start(program, args, { stdio: ["ignore", "pipe", "pipe"] });
    const read = async (from: Readable | null) => {
      let all = "";
      for await (const some of from?.setEncoding("utf8") ?? []) all += some;
      return all;
    };
    const ended = new Promise((done, fail) => child.once("close", done).once("error", fail));
    const [code, said, complained] = await Promise.all([
      ended,
      read(child.stdout),
      read(child.stderr),
    ]);
    if (code !== 0) throw new Error(`${program} ${args.join(" ")} (exit ${code}): ${complained}`);
    return said.trim();
  }
}
