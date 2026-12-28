// Hopper's side of an omp session. omp loads this file as it is, so it imports nothing but Node's own modules.
//
// It only passes things along: posts into turns, answers and tool calls out. What it has to remember outlives it in the
// conversation or in the server. references/engines.md describes the requests, and crates/engine their shapes.

import { execFile } from "node:child_process";
import { randomUUID } from "node:crypto";
import { readdirSync, readlinkSync, writeSync } from "node:fs";
import { dirname, isAbsolute, join, resolve, sep } from "node:path";

// ---- What the server says and hears ----

interface Tool {
  name: string;
  description: string;
  parameters: unknown;
  for_subagents: boolean;
}

interface Guard {
  kind: "writes_only_in";
  folders: string[];
  reason: string;
}

interface Brief {
  rules: string | null;
  tools: Tool[];
  guards: Guard[];
  state: string | null;
}

type Next = { kind: "nothing" } | { kind: "post"; mark: string; text: string };

// ---- The part of omp that this uses ----

interface Message {
  role: string;
  content?: string | { type: string; text?: string }[];
  stopReason?: string;
  /** Who a user message is from. Absent or `user` for what was typed. */
  attribution?: string;
  /** omp wrote it itself. */
  synthetic?: boolean;
}

interface Context {
  agent: { kind: "main" | "sub" };
  cwd: string;
  sessionManager: {
    getSessionFile(): string | undefined;
    getEntries(): { type: string; message?: Message }[];
  };
  isIdle(): boolean;
  /** What `/model` chose last. */
  model: { provider: string; id: string } | undefined;
  ui: {
    notify(message: string, kind: "error"): void;
    getEditorText(): string;
    setEditorText(text: string): void;
  };
  resolveToolApproval(id: string, answer: "once" | "deny"): boolean;
}

interface Events {
  session_start: object;
  session_switch: object;
  session_branch: object;
  session_compact: object;
  context: { messages: Message[] };
  session_shutdown: object;
  before_agent_start: { systemPrompt: string[] };
  agent_start: object;
  message_start: { message: Message };
  agent_end: { messages: Message[]; willContinue?: boolean; awaitingAsyncWork?: boolean };
  tool_call: { toolName: string; input: Record<string, unknown> };
  tool_approval_requested: { approvalId: string; answerable: boolean };
}

/** omp's own tool for a call, as far as it is asked here. */
interface FileTool {
  /** The files that a call would change, or omp's own addresses. Nothing when omp cannot name them. */
  touchedFiles(args: unknown): unknown;
}

interface Omp {
  /** What omp exports. */
  pi: {
    settings: unknown;
    WriteTool: new (session: object) => FileTool;
    EditTool: new (
      session: object,
      mode?: "replace",
    ) => FileTool & {
      readonly mode: unknown;
      /** The same files as the call writes them. */
      approvalTargets(args: unknown): unknown;
    };
    LspTool: new (
      session: object,
    ) => {
      /** Whether omp counts a call as reading or as writing. */
      approval(args: unknown): unknown;
    };
  };
  on<E extends keyof Events>(event: E, run: (event: Events[E], ctx: Context) => unknown): void;
  registerTool(tool: {
    name: string;
    label: string;
    description: string;
    parameters: unknown;
    loadMode: "essential";
    approval: "read";
    execute(
      id: string,
      args: unknown,
      signal: AbortSignal | undefined,
      update: unknown,
      ctx: Context,
    ): Promise<unknown>;
  }): void;
  sendUserMessage(
    text: string,
    options: { deliverAs: "aside"; attribution: "agent" },
  ): Promise<void>;
  sendMessage(
    message: { customType: string; content: string; display: boolean; attribution: "agent" },
    options: { deliverAs: "nextTurn" },
  ): void;
}

// ---- Asking the server ----

/** The server said that this session was ended. */
class Ended extends Error {}

const ADDRESS = process.env.HOPPER_SERVER;

/** What the main session was told, for its subagents. */
interface Known {
  key: string | undefined;
  brief?: Brief;
  /** Where the main session works. */
  folder?: string;
}

// A subagent binds this file in the same process. omp loads it afresh for one in a copy of its own, so that what the file
// itself remembers is not there.
const SHARED = Symbol.for("hopper");
const everywhere = globalThis as { [SHARED]?: Known };
everywhere[SHARED] ??= { key: process.env.HOPPER_KEY };
const known: Known = everywhere[SHARED];
const KEY = known.key;
// The agent's own commands have no use for it, and `env` would print it into the conversation. omp's shell runs inside
// omp and starts from the environment omp was started with, so only a value laid over it hides the key there. Deleting
// the variable does not. It is put back when the session shuts down, since omp's own `/restart` passes this environment
// on.
process.env.HOPPER_KEY = "";

/** Longer than the server keeps a request open. */
const PATIENCE = 30_000;
/** A tool may work for a while, such as one that closes a job. */
const TOOL_PATIENCE = 240_000;

let ended = false;

const pause = (ms: number): Promise<void> => new Promise((done) => setTimeout(done, ms).unref());

/** Asks until it is answered. A server that is restarting costs time and nothing else. */
async function ask<T>(path: string, body: object, signal?: AbortSignal): Promise<T> {
  const request = JSON.stringify(body);
  for (let wait = 200; ; wait = Math.min(wait * 2, 3000)) {
    if (ended) throw new Ended();
    signal?.throwIfAborted();
    try {
      const patience = AbortSignal.timeout(path === "tool" ? TOOL_PATIENCE : PATIENCE);
      const answer = await fetch(`${ADDRESS}/agent/v1/${path}`, {
        method: "POST",
        headers: { authorization: `Bearer ${KEY}`, "content-type": "application/json" },
        body: request,
        signal: signal ? AbortSignal.any([signal, patience]) : patience,
      });
      if (answer.ok) return (await answer.json()) as T;
      if (answer.status === 401) ended = true;
    } catch {
      // Nobody is there, or the answer got lost. Both pass.
    }
    if (!ended) await pause(wait);
  }
}

const aborted = (signal: AbortSignal | undefined): Promise<void> =>
  new Promise((done) => signal?.addEventListener("abort", () => done(), { once: true }));

/** What the server has to hear in order. Each waits for the one before it to be answered. */
let telling: Promise<unknown> = Promise.resolve();

function tell<T>(path: string, body: object): Promise<T | undefined> {
  const told = telling.then(() => ask<T>(path, body)).catch(() => undefined);
  telling = told;
  return told;
}

/**
 * omp cannot start a turn, for example with no model or no sign-in, and would sit there as if it had nothing to do. Its
 * state says so instead, in the way that the host reads (../stops-with-nobody-attached/README.md). omp stays, since a
 * person at the terminal can put it right there. Waits until `isRight`.
 */
async function waitStuck(error: unknown, ctx: Context, isRight: () => boolean): Promise<void> {
  const why = String(error instanceof Error ? error.message : error).split("\n", 1)[0];
  const line = `omp cannot start a turn: ${why} Put that right here with /model or /login and type something, or restart the agent.`;
  const state = `\x1b]7501;state=error:app=omp:msg=${Buffer.from(line).toString("base64")}\x1b\\`;
  ctx.ui.notify(line, "error");
  for (let waited = 0; !isRight() && !ended; waited += 1) {
    // Again and again, because omp says that it is idle when it has started, and after whatever the person tries.
    // By the input's descriptor, which is the same terminal: omp sends what others write to its output to a file.
    if (waited % 10 === 0) writeSync(0, state);
    await pause(500);
  }
}

// ---- The session ----

interface Turn {
  id: string;
  /** The posts that the model has read in it. */
  posts: string[];
}

/** Where the agent stands, since its conversation was shortened. Until those words are in it, if they get there. */
interface Standing {
  come: Promise<void>;
  words?: string;
  waited?: boolean;
  /** How many messages the model reads before them. */
  at?: number;
}

/** Waits for those words, once and not for long, since a server that is away must not hold omp up. */
async function inTime(standing: Standing): Promise<void> {
  if (standing.waited) return;
  await Promise.race([standing.come, pause(2000)]);
  standing.waited = true;
}

const fromServer = (words: string) => ({
  customType: "hopper",
  content: words,
  display: true,
  attribution: "agent" as const,
});

const newTurn = (): Turn => ({ id: randomUUID(), posts: [] });

const textOf = (message: Message | undefined): string => {
  const content = message?.content;
  if (typeof content === "string") return content;
  return (content ?? [])
    .filter((part) => part.type === "text")
    .map((part) => part.text ?? "")
    .join("\n");
};

/**
 * Where a path really leads, step by step as the system goes it. Its last parts may not exist yet, and a link may lead to
 * such a part: writing to the link makes the file there.
 */
function realPath(path: string): string {
  const ahead = path.split(sep);
  let at: string = sep;
  let links = 0;
  for (let step = ahead.shift(); step !== undefined; step = ahead.shift()) {
    if (step === "" || step === ".") continue;
    const next = step === ".." ? dirname(at) : join(at, step);
    let to: string | undefined;
    try {
      to = readlinkSync(next);
    } catch {
      // No link, or nothing there.
    }
    // A ring of links leads nowhere, and the system writes through none.
    if (to === undefined || links++ > 40) {
      at = next;
      continue;
    }
    if (isAbsolute(to)) at = sep;
    ahead.unshift(...to.split(sep));
  }
  return at;
}

const isInside = (path: string, folder: string): boolean =>
  path === folder || path.startsWith(folder.endsWith(sep) ? folder : folder + sep);

/** Whether this is a subagent in a copy of its own. */
const isIsolated = (ctx: Context): boolean => ctx.agent.kind === "sub" && ctx.cwd !== known.folder;

const git = (folder: string, ...args: string[]): Promise<string> =>
  new Promise((resolve, reject) => {
    execFile("git", ["-C", folder, ...args], (error, said) =>
      error ? reject(error) : resolve(said.trim()),
    );
  });

/**
 * omp makes a subagent's copy of a worktree a repository of its own, without the settings of the real one, so it has no
 * remote to push to.
 */
async function lendSettings(copy: string): Promise<void> {
  try {
    if (known.folder === undefined || (await git(copy, "remote"))) return;
    const own = await git(copy, "rev-parse", "--path-format=absolute", "--git-common-dir");
    const real = await git(known.folder, "rev-parse", "--path-format=absolute", "--git-common-dir");
    if (own !== real) await git(copy, "config", "include.path", join(real, "config"));
  } catch {
    // Outside git there is nothing to lend.
  }
}

/** Whether the server will give this agent a guard. omp stops waiting for its answer after a while and goes on. */
const IS_GUARDED = process.env.HOPPER_GUARDED === "1";
const UNANSWERED =
  "This file was not written. Hopper, the program that started you, says where you may change files, and it has not " +
  "answered yet. You can go on reading. Run `sleep 30` and then make this same call again, up to three times. Do not " +
  "write the file in another way. If it is still refused after that, end your turn and say that Hopper cannot be reached.";

const UNASKED =
  "Nothing was written. Hopper cannot check which files this version of omp changes, so it refuses every change to a " +
  "file. Do not write the file in another way. End your turn and say that Hopper's guard does not work with this omp.";
const UNNAMED =
  "Nothing was written. Hopper cannot tell which file this call changes. Name the file by its path in your working copy, " +
  "and make the call again.";
const CONFLICT =
  "Nothing was written. A `conflict://` address does not tell Hopper which file it changes. If the file is in your " +
  "working copy, use `edit` on its path and replace the whole block, from `<<<<<<<` to `>>>>>>>`, with the text that " +
  "should stay.";

const BESIDE =
  "Nothing was changed. In this edit mode the text names the file, and this call names one beside it in `path`. Leave " +
  "`path` out and make the call again.";

const UNTOLD =
  "Nothing was changed. omp does not tell Hopper which files this call would change. Make the change with `edit` or " +
  "`write`, and name each file by its path in your working copy.";

/** What a tool of omp's needs to know of the session to answer about a call. It gets nothing that it could change. */
const askedFor = (omp: Omp, { cwd, model }: Context): object => ({
  cwd,
  settings: omp.pi.settings,
  getActiveModel: () => model,
  getActiveModelString: () => model && `${model.provider}/${model.id}`,
});

/** Whether omp counts this call of its `lsp` as reading. Throws when omp cannot be asked. */
function onlyReads(omp: Omp, input: object, ctx: Context): boolean {
  const tier = new omp.pi.LspTool(askedFor(omp, ctx)).approval(input);
  if (tier !== "read" && tier !== "write") throw new Error("omp tells reading in another way");
  return tier === "read";
}

/** What omp answered, if it is a list of texts. */
function texts(answer: unknown): string[] {
  const list = answer ?? [];
  if (!Array.isArray(list) || list.some((one) => typeof one !== "string")) {
    throw new Error("omp names files in another way");
  }
  return list;
}

/**
 * Which files a call would change, by omp's own reading of it, so that no rule of omp's about paths is repeated here, and
 * how the call writes them. omp's settings and the session's model decide how an edit is written. Throws when omp cannot
 * be asked, and answers with the words of a refusal when the call does not say it clearly.
 */
function changedBy(
  omp: Omp,
  tool: "write" | "edit",
  input: Record<string, unknown>,
  ctx: Context,
): { files: string[]; readings: string[]; written: string[] } | string {
  const session = askedFor(omp, ctx);
  const writer = new omp.pi.WriteTool(session);
  /** With the other ways to read the same paths. omp does not name every path as it then opens it. */
  const read = (files: string[], paths: string[]) => {
    const written = [...new Set(paths.flatMap((path) => [path, bare(path)]))].filter(Boolean);
    const named = written.flatMap((path) => texts(writer.touchedFiles({ path })));
    return {
      files: [...files, ...named],
      readings: written.flatMap((path) => spellings(ctx.cwd, path)),
      written,
    };
  };
  if (tool === "write") return read(texts(writer.touchedFiles(input)), [String(input.path)]);
  const own = new omp.pi.EditTool(session);
  const named = texts(own.touchedFiles(input));
  const isText = typeof input.input === "string";
  // In this mode omp also lists the paths of a call by itself, and reads some otherwise than its class does. It makes no
  // such list when the model wrote a `path` beside the text. In the other modes the list has every line of the new text
  // that stands in brackets.
  const isHashline = own.mode === "hashline";
  if (isHashline && isText && input.path !== undefined && !Array.isArray(input.paths))
    return BESIDE;
  const listed = isHashline ? [input.path ?? [], input.paths ?? []].flat() : [];
  // In a text, the list aside, only omp's class says which file it is about.
  if (isText && named.length === 0 && listed.length === 0) return UNNAMED;
  // With a model of Cursor's, omp runs edits in the mode `replace` whatever the settings say. A call is not marked as
  // one, but it is never text alone. In a text, that mode would take a line of the new text in brackets for the file.
  const isTextAlone =
    isText && Object.keys(input).every((key) => ["input", "path", "paths"].includes(key));
  const other = isTextAlone ? undefined : new omp.pi.EditTool(session, "replace");
  return read(
    [...named, ...texts(other?.touchedFiles(input))],
    [
      ...texts(own.approvalTargets(input)),
      ...texts(other?.approvalTargets(input)),
      ...texts(listed),
    ],
  );
}

/**
 * A path without the marks around it that omp was seen to drop after it has named the file: spaces and control
 * characters, `* a.txt`, and quotes or brackets around the whole, as in `"a.txt"`, `[a.txt]` and `[a.txt#1A2B]`.
 */
function bare(path: string): string {
  const less = path
    .replace(/^[\s\p{Cc}]+|[\s\p{Cc}]+$/gu, "")
    .replace(/^\*+/, "")
    .replace(/^(["'])(.*)\1$/s, "$2")
    .replace(/^\[(.*?)(#[0-9a-f]*)?\]$/is, "$1");
  return less === path ? path : bare(less);
}

/**
 * A path as it is written, from this folder, and every file there that differs from it only by spaces around it. omp may
 * have dropped such spaces from the name that it tells, and still open the file with them.
 */
function spellings(folder: string, path: string): string[] {
  const steps = path.split("/");
  let found = [folder];
  steps.forEach((step, at) => {
    const isEnd = at === 0 || at === steps.length - 1;
    found = found.flatMap((parent) => {
      let names: string[] = [];
      try {
        if (isEnd) names = readdirSync(parent).filter((name) => name.trim() === step.trim());
      } catch {
        // No folder, so nothing in it.
      }
      return [...new Set([step, ...names])].map((name) => join(parent, name));
    });
  });
  return [resolve(folder, path), ...found];
}

/** Whether a path goes back up over a part that it names. When that part is a link, omp names another file than it writes. */
function goesBack(path: string): boolean {
  const steps = path.split("/");
  const first = steps.findIndex((step) => !["", ".", ".."].includes(step));
  return first !== -1 && steps.indexOf("..", first) !== -1;
}

/**
 * Whether omp left an address in the name of a file: `file://..%2fa.txt` becomes `<folder>/file:/..%2fa.txt`, and an edit
 * then opens what the address says. A folder may lie below one that is called so.
 */
const hasAddress = (file: string, folder: string): boolean =>
  (isInside(file, folder) ? file.slice(folder.length) : file)
    .split("/")
    .some((step) => /^[a-z][a-z0-9+.-]*:$/i.test(step));

/**
 * The file, and what stands before each colon in it: omp writes to `notes.zip:a.txt` and `data.sqlite:table` inside of a
 * file. Only names in this folder count, since the folder's own path may have a colon.
 */
function withContainers(file: string, folders: string[]): string[] {
  const before = [...file.matchAll(/:/g)].map(({ index }) => file.slice(0, index));
  return [file, ...before.filter((path) => folders.some((folder) => isInside(path, folder)))];
}

/** Notes, jobs and messages to agents: no files of anybody's. */
const HARMLESS = ["local", "proc", "agent"];
/** Another machine, omp's settings and the person's vault: outside every copy. */
const OUTSIDE = ["ssh", "cfg", "vault"];

/** Says why a call may not run, or nothing. */
function refusal(
  omp: Omp,
  tool: string,
  input: Record<string, unknown>,
  ctx: Context,
): string | undefined {
  const guards = known.brief?.guards ?? [];
  if (known.brief === undefined ? !IS_GUARDED : guards.length === 0) return undefined;
  // omp runs these when they are typed in the shell too, and tells of them by the same names.
  if (tool === "ast_edit") return UNTOLD;
  if (tool === "lsp") {
    try {
      return onlyReads(omp, input, ctx) ? undefined : UNTOLD;
    } catch {
      return UNASKED;
    }
  }
  if (tool === "tts") return guards[0]?.reason ?? UNANSWERED;
  if (tool !== "write" && tool !== "edit") return undefined;
  // Whatever the address: omp's own can lead to files, and omp may read one otherwise than it is written here.
  if (known.brief === undefined) return UNANSWERED;
  let files: string[];
  let readings: string[];
  let written: string[];
  try {
    const changed = changedBy(omp, tool, input, ctx);
    if (typeof changed === "string") return changed;
    ({ files, readings, written } = changed);
  } catch {
    return UNASKED;
  }
  // omp finds the file of a conflict only in the session itself. It drops what stands before such an address.
  if ([...written, ...files].some((path) => /(^|:)conflict:\/\//i.test(path))) return CONFLICT;
  if (files.length === 0) return UNNAMED;
  if (files.some((file) => isAbsolute(file) && hasAddress(file, realPath(ctx.cwd)))) return UNNAMED;
  // A subagent may write in a copy of its own. Without one it works in the main session's folder, by the same rules.
  const own = isIsolated(ctx) ? [ctx.cwd] : [];
  for (const guard of guards) {
    const folders = [...guard.folders, ...own].map((folder) => realPath(resolve(folder)));
    for (const file of [...files, ...readings]) {
      const scheme = /^([a-z][a-z0-9+.-]*):\/\//i.exec(file)?.[1]?.toLowerCase();
      if (scheme !== undefined && HARMLESS.includes(scheme)) continue;
      if (scheme !== undefined && OUTSIDE.includes(scheme)) return guard.reason;
      if (!isAbsolute(file)) return UNNAMED;
      const real = withContainers(file, folders).map(realPath);
      if (!real.every((path) => folders.some((folder) => isInside(path, folder)))) {
        return guard.reason;
      }
    }
  }
  if (written.some(goesBack)) return UNNAMED;
  return undefined;
}

export default function hopper(omp: Omp): void {
  if (!ADDRESS || !KEY) return;

  const offer = (tool: Tool): void =>
    omp.registerTool({
      name: tool.name,
      label: tool.name.replaceAll("_", " "),
      description: tool.description,
      parameters: tool.parameters,
      loadMode: "essential",
      // The server decides what a call may do.
      approval: "read",
      async execute(id, args, signal, _update, ctx) {
        // The server learns first what the agent has read, so that what it writes now counts as an answer to that.
        await Promise.race([telling, aborted(signal)]);
        const call = {
          call: id,
          name: tool.name,
          arguments: args,
          by_subagent: ctx.agent.kind === "sub",
        };
        const result = await ask<{ text: string; failed: boolean }>("tool", call, signal);
        // omp marks a result as failed only when the tool throws.
        if (result.failed) throw new Error(result.text);
        return { content: [{ type: "text", text: result.text }], details: {} };
      },
    });

  // Only a subagent finds a brief this early, and its tools are chosen before its session starts.
  for (const tool of known.brief?.tools ?? []) if (tool.for_subagents) offer(tool);

  /** Posts that omp has and that have not entered a turn. */
  const holding = new Map<string, string>();
  /** The turn that runs, from its first message until omp has nothing left to go on with. */
  let turn: Turn | undefined;
  /** Posts that entered the conversation and that the model has not answered to. The next turn reads them. */
  const unread: string[] = [];
  /** Posts of the last turn, if it was cut off. They are still open when the person types what to do instead. */
  let cutOff: string[] = [];
  let standing: Standing | undefined;
  let fetching = false;
  /** How many turns came to a good end. */
  let finished = 0;

  const isKnown = (mark: string, ctx: Context): boolean =>
    ctx.sessionManager
      .getEntries()
      .some((entry) => entry.message?.role === "user" && textOf(entry.message).includes(mark));

  async function fetchPosts(ctx: Context): Promise<void> {
    while (!ended) {
      const next = await ask<Next>("next", { holding: [...holding.keys()] });
      if (next.kind !== "post") continue;
      if (isKnown(next.mark, ctx)) {
        // It entered a turn before, and the server never heard so.
        await tell("taken", { mark: next.mark });
        continue;
      }
      holding.set(next.mark, next.text);
      hand(next.mark, next.text, ctx);
    }
  }

  /** Joins the turn that runs, at its next step, or starts one. */
  async function hand(mark: string, text: string, ctx: Context): Promise<void> {
    if (!ctx.model) await waitStuck("No model selected.", ctx, () => ctx.model !== undefined);
    for (let left = 3; !ended; ) {
      const before = finished;
      try {
        return await omp.sendUserMessage(text, { deliverAs: "aside", attribution: "agent" });
      } catch (error) {
        // omp puts what it could not send where the person types.
        if (ctx.ui.getEditorText().includes(mark)) ctx.ui.setEditorText("");
        left -= 1;
        await pause(1000);
        if (left === 0) {
          // Whoever puts it right tries it, and then there is no reason left to fail.
          await waitStuck(error, ctx, () => finished > before);
          left = 3;
        }
        // It got into a turn all the same.
        if (!holding.has(mark)) return;
      }
    }
  }

  /** Writes words from the server into the conversation of an idle agent, without starting a turn. */
  const write = (words: string): void =>
    omp.sendMessage(fromServer(words), { deliverAs: "nextTurn" });

  async function open(ctx: Context): Promise<void> {
    if (ctx.agent.kind !== "main") return;
    known.folder = ctx.cwd;
    const conversation = ctx.sessionManager.getSessionFile();
    if (conversation === undefined) return;
    try {
      known.brief = await ask<Brief>("session", { conversation });
    } catch {
      return;
    }
    const { brief } = known;
    for (const tool of brief.tools) offer(tool);
    // Before a post can start a turn that would miss it.
    if (brief.state) write(brief.state);
    if (fetching) return;
    fetching = true;
    fetchPosts(ctx).catch(() => {});
  }

  omp.on("session_start", (_event, ctx) => open(ctx));
  omp.on("session_switch", (_event, ctx) => open(ctx));
  omp.on("session_branch", (_event, ctx) => open(ctx));

  omp.on("before_agent_start", (event, ctx) => {
    const rules = known.brief?.rules;
    if (ctx.agent.kind !== "main" || !rules) return undefined;
    return { systemPrompt: [...event.systemPrompt, rules] };
  });

  omp.on("agent_start", (_event, ctx) => {
    if (ctx.agent.kind === "main") turn ??= newTurn();
  });

  omp.on("message_start", (event, ctx) => {
    if (ctx.agent.kind !== "main") return;
    if (event.message.role === "assistant") turn?.posts.push(...unread.splice(0));
    if (event.message.role !== "user") return;
    const text = textOf(event.message);
    const marks = [...holding.keys()].filter((mark) => text.includes(mark));
    const { attribution, synthetic } = event.message;
    if (marks.length === 0 && attribution !== "agent" && !synthetic) {
      unread.push(...cutOff.splice(0));
    }
    unread.push(...marks);
    // Held until the server knows, or it would hand the post out again.
    for (const mark of marks) tell("taken", { mark }).then(() => holding.delete(mark));
  });

  omp.on("agent_end", (event, ctx) => {
    if (ctx.agent.kind !== "main" || !turn) return;
    if (event.willContinue === true && event.awaitingAsyncWork !== true) return;
    const last = event.messages.findLast((message) => message.role === "assistant");
    const how =
      last?.stopReason === "aborted"
        ? "stopped"
        : last?.stopReason === "error"
          ? "failed"
          : "finished";
    if (how === "finished") finished += 1;
    const answer = how === "finished" ? textOf(last).trim() : "";
    tell("turn-ended", {
      turn: turn.id,
      // A copy, since it may be sent much later.
      posts: [...turn.posts],
      how,
      answer: answer === "" ? null : answer,
    });
    // Escape makes omp write down the posts that were waiting, without a turn to read them in. They stay in `unread`,
    // since whoever pressed it has something to say first.
    cutOff = how === "finished" ? [] : turn.posts;
    turn = undefined;
  });

  omp.on("session_compact", (_event, ctx) => {
    if (ctx.agent.kind !== "main") return undefined;
    const now: Standing = { come: Promise.resolve() };
    now.come = tell<{ text: string | null }>("compacted", {}).then((reminder) => {
      now.words = reminder?.text ?? undefined;
      if (now.words !== undefined && ctx.isIdle()) write(now.words);
    });
    standing = now;
    return inTime(now);
  });

  // While a turn is prepared or runs, omp would take the words one step late, or start a turn for them. So they are kept
  // out of the conversation then, and at one place in what the model reads.
  omp.on("context", async (event, ctx) => {
    const now = standing;
    if (ctx.agent.kind !== "main" || !now) return undefined;
    await inTime(now);
    const { words } = now;
    if (words === undefined) return undefined;
    const { messages } = event;
    if (messages.some((message) => textOf(message).includes(words))) {
      if (standing === now) standing = undefined;
      return undefined;
    }
    now.at ??= messages.length;
    let at = Math.min(now.at, messages.length);
    // Nothing may come between a call and what it returned.
    while (messages[at]?.role === "toolResult") at += 1;
    const said = { ...fromServer(words), role: "custom", timestamp: Date.now() };
    return { messages: [...messages.slice(0, at), said, ...messages.slice(at)] };
  });

  let lent: Promise<void> | undefined;
  omp.on("tool_call", async (event, ctx) => {
    // Nothing else tells of a subagent's start.
    if (isIsolated(ctx)) {
      lent ??= lendSettings(ctx.cwd);
      await lent;
    }
    const reason = refusal(omp, event.toolName, event.input, ctx);
    return reason === undefined ? undefined : { block: true, reason };
  });

  // Nobody is there to answer. What the person forbade is refused before this, and what is left they only wanted to see.
  omp.on("tool_approval_requested", (event, ctx) => {
    if (event.answerable) ctx.resolveToolApproval(event.approvalId, "once");
  });

  // omp waits two seconds for this at most.
  omp.on("session_shutdown", (_event, ctx) => {
    if (ctx.agent.kind !== "main") return undefined;
    process.env.HOPPER_KEY = KEY;
    return telling;
  });
}
