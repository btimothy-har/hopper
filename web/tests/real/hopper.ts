import { type ChildProcess, execFile } from "node:child_process";
import { mkdir, mkdtemp, readdir, readFile, realpath, rename, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { createInterface } from "node:readline";
import { DatabaseSync } from "node:sqlite";
import type { Readable, Writable } from "node:stream";
import { promisify } from "node:util";
import { test as base, type Page } from "@playwright/test";
import type { AgentsResponse, Blueprint, BlueprintsResponse } from "../../src/wire";
import { readSample, sampleFolder } from "../prototype/walkthroughs";
import { Apart, CORE } from "./apart";
import { claimPort, type Port } from "./port";

export { expect, type Page } from "@playwright/test";
export { CORE } from "./apart";

/** Asks the server as the open page would, for what the app has no place for. */
export const ask = <T>(page: Page, path: string, body?: object): Promise<T> =>
  page.evaluate(
    async ([path, body]) => {
      const answer = await fetch(`/api/v1/${path}`, {
        ...(body && { method: "POST", body: JSON.stringify(body) }),
        headers: { "Content-Type": "application/json" },
      });
      if (!answer.ok) throw new Error(`${path}: ${await answer.text()}`);
      return answer.json();
    },
    [path, body] as const,
  );

/** Says something to an agent as its terminal would. The app has no such place, and typing needs a terminal. */
export async function tell(page: Page, name: string, text: string): Promise<void> {
  const { agents } = await ask<AgentsResponse>(page, "agents");
  const agent = agents.find(({ person }) =>
    person.kind === "operator" ? person.job.name === name : name === "Foreman",
  );
  if (!agent) throw new Error(`there is no ${name}`);
  await ask(page, `conversations/${agent.conversation_id}/posts`, { text });
}

/** The newest blueprint there is. The app does not show blueprints: they are between an Operator and its Foreman. */
export async function newestBlueprint(page: Page): Promise<Blueprint | undefined> {
  return (await ask<BlueprintsResponse>(page, "blueprints?over=true")).blueprints[0];
}

/** Signs in and adds a worksite, as a person does it. */
export async function addWorksite(page: Page, hopper: Hopper, folder: string): Promise<void> {
  await page.goto(await hopper.run("link"));
  await page.getByRole("button", { name: "Add a worksite" }).click();
  await page.getByLabel(/^Folder/).fill(folder);
  await page.getByRole("button", { name: "Add", exact: true }).click();
  await base.expect(page.getByRole("dialog")).toHaveCount(0);
}

/** Writes in `general`, which is what brings a Foreman online. */
export async function write(page: Page, text: string): Promise<void> {
  await page.goto("/#/channels");
  await page.getByRole("link", { name: /general/ }).click();
  await page.getByRole("textbox", { name: "Write in #general" }).fill(text);
  await page.getByRole("button", { name: "Send" }).click();
  await base.expect(page.getByRole("textbox", { name: "Write in #general" })).toHaveValue("");
}

/** Says something on the ticket that is open. */
export async function comment(page: Page, text: string): Promise<void> {
  await page.getByRole("button", { name: "Add a comment" }).click();
  await page.getByRole("textbox", { name: "Add a comment" }).fill(text);
  await page.getByRole("button", { name: "Send" }).click();
  await base.expect(page.getByRole("button", { name: "Add a comment" })).toBeVisible();
}

const BINARY = resolve(
  process.env.HOPPER_BINARY ?? join(import.meta.dirname, "../../../target/debug/hopper"),
);

/** The same program with an engine in it that does what its posts say. */
const WITH_FAKE_ENGINE = join(import.meta.dirname, "../../../target/debug/examples/fake-hopper");

/** Writes what no browser can into a test's own store. */
const WALK = join(import.meta.dirname, "../../../target/debug/examples/walk");

const KEEPER = join(import.meta.dirname, "../../../crates/host/rig/keeper.sh");

/** Stops the test's core and server and removes its folders, also when the test is killed. The script says how. */
class Keeper {
  private constructor(
    private readonly tells: Writable,
    private readonly says: AsyncIterator<string>,
  ) {}

  /** Starts a core, if the test is to have one. */
  static async start(apart: Apart, hasCore: boolean, folders: string[]): Promise<Keeper> {
    const program = hasCore ? (CORE ?? "") : "";
    // Node closes a program's input when the program ends, and the script goes on in the background after that.
    const reads = 'exec /bin/sh "$0" "$@" <&3';
    const script = await apart.start("/bin/sh", ["-c", reads, KEEPER, program, ...folders], {
      stdio: ["ignore", "pipe", "inherit", "pipe"],
      // In a process group of its own.
      detached: true,
    });
    const [, says, , tells] = script.stdio;
    const lines = createInterface({ input: says as Readable })[Symbol.asyncIterator]();
    const keeper = new Keeper(tells as Writable, lines);
    await keeper.hears("ready", "the core did not start, or the keeper refused and said why");
    return keeper;
  }

  private async hears(word: string, otherwise: string): Promise<void> {
    if ((await this.says.next()).value !== word) throw new Error(otherwise);
  }

  /** Has it end this server too. */
  minds(server: number | undefined): void {
    this.tells.write(`server ${server}\n`);
  }

  /** The test has stopped its servers. */
  async finish(): Promise<void> {
    this.tells.end("done\n");
    await this.hears("stopped", "the core did not stop");
  }
}

/**
 * The id, if it can be of a process of the test's own. A missing one must not become a number: from 0 or 1 a walk goes
 * over the whole machine, and a signal to 0, -0 or -1 reaches what the test did not start.
 */
export function ownId(pid: number | undefined): number {
  if (pid !== undefined && Number.isInteger(pid) && pid > 1) return pid;
  throw new Error(
    `${pid} is not the id of a process of the test's own: give one of a program the test started`,
  );
}

/** These processes and all that they started, with everything that those started. */
export async function withDescendants(pids: number[]): Promise<number[]> {
  const { stdout } = await promisify(execFile)("ps", ["-axo", "pid=,ppid="]);
  const lines = stdout.trim().split("\n");
  const parents = lines.map((line) => line.trim().split(/\s+/).map(Number));
  const found = pids.map(ownId);
  // It grows while it is walked, down to the last descendant.
  for (const parent of found) {
    for (const [pid, parentPid] of parents) if (pid && parentPid === parent) found.push(pid);
  }
  return found;
}

/** The real program, with a folder of its own that outlives each run of the server. */
export class Hopper {
  private server: ChildProcess | null = null;

  private constructor(
    private readonly home: string,
    readonly url: string,
    private readonly program: string,
    private readonly apart: Apart,
    private readonly hasCore: boolean,
    private readonly keeper: Keeper,
    private readonly port: Port,
  ) {}

  /** With agents, they run on the fake engine, in the terminals of a core of the test's own if it is to have one. */
  static async make(agents: Agents): Promise<Hopper> {
    const hasCore = agents === "in a core";
    const home = await realpath(await mkdtemp(join(tmpdir(), "hopper-web-")));
    const apart = await Apart.make(home, hasCore);
    const keeper = await Keeper.start(apart, hasCore, [home, apart.folder]);
    // The page has to find the server again at the same address after a restart.
    const port = await claimPort();
    await mkdir(join(home, "config"));
    // The fake engine keeps its conversations here.
    if (agents !== "none") await mkdir(join(home, "talks"));
    await writeFile(join(home, "config/settings.json"), JSON.stringify({ port: port.number }));
    const program = agents === "none" ? BINARY : WITH_FAKE_ENGINE;
    const url = `http://127.0.0.1:${port.number}`;
    return new Hopper(home, url, program, apart, hasCore, keeper, port);
  }

  /** A repository with one commit. */
  async repository(): Promise<string> {
    const folder = join(this.home, "repo");
    await mkdir(folder);
    const who = ["-c", "user.name=T", "-c", "user.email=t@example.net"];
    const git = (...args: string[]) => promisify(execFile)("git", args, { cwd: folder });
    await git("init", "-q", "-b", "main");
    await git(...who, "commit", "-q", "--allow-empty", "-m", "first");
    return folder;
  }

  async start(): Promise<void> {
    const server = await this.apart.start(this.program, ["serve"], {
      stdio: ["ignore", "pipe", "inherit"],
    });
    this.server = server;
    this.keeper.minds(server.pid);
    await new Promise<void>((done, fail) => {
      server.once("error", fail);
      server.once("exit", () => fail(new Error("the server ended before it listened")));
      createInterface({ input: server.stdout as Readable }).on("line", (line) => {
        if (line.includes("listening on http://")) done();
      });
    });
  }

  /** `SIGKILL` ends it as a crash would. */
  async stop(signal: "SIGTERM" | "SIGKILL" = "SIGTERM"): Promise<void> {
    const server = this.server;
    this.server = null;
    if (!server || server.exitCode !== null) return;
    const ended = new Promise((done) => server.once("exit", done));
    server.kill(signal);
    await ended;
  }

  /** What a command of the program prints. */
  async run(...args: string[]): Promise<string> {
    return this.apart.run(this.program, args);
  }

  /** Has an agent make a walkthrough of ticket 1, from one of the samples. Agents have no tool for it yet. */
  async walk(sample: string): Promise<void> {
    const changes = join(this.home, "changes.json");
    await writeFile(changes, JSON.stringify(readSample(sample).changes));
    await this.apart.run(WALK, ["make", sampleFolder(sample), changes]);
  }

  /** Has that agent answer a comment on it. */
  async answer(comment: number, words: string): Promise<void> {
    await this.apart.run(WALK, ["answer", `${comment}`, words]);
  }

  /** What a run with a core has of its own: the folders, and the ids of the core, of the server and of all below them. */
  async own(): Promise<{ folders: string[]; pids: number[] }> {
    if (!this.hasCore)
      throw new Error('this test has no core: give it one with `agents: "in a core"`');
    const status = await this.apart.run(CORE ?? "", ["server", "status", "--json"]);
    const pids = await withDescendants([JSON.parse(status).pid, ownId(this.server?.pid)]);
    return { folders: [this.home, this.apart.folder], pids };
  }

  /** All that the server has written to its log. */
  async log(): Promise<string> {
    const folder = join(this.home, "state/logs");
    const files = await readdir(folder);
    return (await Promise.all(files.map((file) => readFile(join(folder, file), "utf8")))).join("");
  }

  /** Makes every sign-in link that is open too old, as if its ten minutes had passed. */
  async letLinksExpire(): Promise<void> {
    const store = new DatabaseSync(join(this.home, "state/hopper.db"));
    const { changes } = store
      .prepare("UPDATE tokens SET expires_at = 1 WHERE kind = 'link' AND ended_at IS NULL")
      .run();
    store.close();
    if (!changes) throw new Error("there is no open link");
  }

  /** What the file of settings says. */
  async settings(): Promise<unknown> {
    return JSON.parse(await readFile(join(this.home, "config/settings.json"), "utf8"));
  }

  /** As a person does it in an editor. */
  async writeSettings(settings: object): Promise<void> {
    await writeFile(join(this.home, "config/settings.json"), JSON.stringify(settings));
  }

  /** Dates every backup a day back, as if a day had passed. The next start then makes a new one. */
  async letADayPass(): Promise<void> {
    const folder = join(this.home, "state/backups");
    // Oldest first, so that none takes the name of another.
    for (const file of (await readdir(folder)).sort()) {
      const before = new Date(Date.parse(file.replace(".db", "")) - 86_400_000);
      await rename(join(folder, file), join(folder, `${before.toISOString().slice(0, 10)}.db`));
    }
  }

  async remove(): Promise<void> {
    await this.stop("SIGKILL");
    await this.keeper.finish();
    await this.port.release();
  }
}

type Agents = "none" | "without a core" | "in a core";

export const test = base.extend<{
  agents: Agents;
  hopper: Hopper;
  complaints: string[];
}>({
  agents: ["none", { option: true }],
  hopper: async ({ agents }, use) => {
    const hopper = await Hopper.make(agents);
    try {
      await hopper.start();
      await use(hopper);
    } finally {
      await hopper.remove();
    }
  },
  baseURL: ({ hopper }, use) => use(hopper.url),
  /** What the browser refused because of the server's content security policy, and errors nobody caught. */
  complaints: [
    async ({ context }, use) => {
      const complaints: string[] = [];
      context.on("console", (message) => {
        if (/content security policy/i.test(message.text())) complaints.push(message.text());
      });
      context.on("weberror", (error) => complaints.push(String(error.error())));
      await use(complaints);
      base.expect(complaints).toEqual([]);
    },
    { auto: true },
  ],
});
