// Hopper's side of a Claude Code session. Claude Code loads this file as it is, in an environment of its own without
// Node: everything outside is reached through `$`, which only functions at the top level of this file may be given.
//
// It only passes things along: posts into turns, answers and tool calls out. What it has to remember outlives it in the
// conversation or in the server. references/engines.md describes the requests, and crates/engine their shapes.

// ---- What the server says and hears ----

interface Tool {
  name: string;
  description: string;
  parameters: Record<string, unknown>;
  for_subagents: boolean;
}

interface Brief {
  rules: string | null;
  tools: Tool[];
  state: string | null;
}

type Next = { kind: "nothing" } | { kind: "post"; mark: string; text: string };

// ---- The part of Claude Code that this uses ----

interface Block {
  type: string;
  text?: string;
}

interface Row {
  type: "user" | "assistant" | "attachment" | "system";
  role?: "user" | "assistant";
  content: Block[];
}

interface ToolAnswer {
  deny?: string;
  isError?: boolean;
  result?: unknown;
  context?: readonly string[];
}

interface Offer {
  isOffered: boolean;
  /** Shows a changed answer from the next request on, also in a conversation that has begun. */
  breakPromptCache?: boolean;
}

/** Every event of a subagent carries its id. */
interface Loop {
  agentId?: string;
}

interface Events {
  "session.start": [object, unknown];
  "session.end": [{ reason: string }, unknown];
  "session.append": [
    Loop & { message: Row; door: string; origin: { kind: string }; uuid: string },
    unknown,
  ];
  "session.compact": [Loop & { trigger: string }, { skip?: string }];
  "prompt.submit": [
    { text: string; context?: readonly string[]; origin: { kind: string } },
    unknown,
  ];
  "prompt.compose": [object, { sections: readonly { id: string; text: string; scope: string }[] }];
  "prompt.attachment": [{ text: string; origin: { kind: string } }, { text: string | null }];
  "turn.start": [Loop & { turnId: string }, unknown];
  "turn.complete": [Loop & { turnId: string; answer: string; reason: string }, unknown];
  "tool.call": [
    Loop & { tool: string; tool_use_id: string; [argument: string]: unknown },
    ToolAnswer,
  ];
  "agent.spawn": [{ model?: string }, unknown];
  "agent.report": [{ agentId: string }, { text?: string; consumed?: string }];
  "tool.offer": [
    Loop & { tool: string; for: "list" | "call"; provider: { plugin: string } },
    Offer,
  ];
  "tool.describe": [{ tool: string }, { description: string }];
  "vcs.isolate": [
    { agentId?: string; for: string; from: string; name: string },
    { path?: string; vcs?: string; branch?: string; deny?: string },
  ];
}

type Hook<E extends keyof Events> = (
  $: Claude,
  event: Events[E][0],
  next: ((event: Events[E][0]) => Promise<Events[E][1]>) & { signal: AbortSignal },
) => Promise<Events[E][1]> | Events[E][1];

/** One request to the model. Its answer comes in pieces, so its hook hands them on as they come. */
type Step = Loop & { effort?: string };
type StepHook = (
  $: Claude,
  event: Step,
  next: (event: Step) => AsyncGenerator<unknown, unknown>,
) => AsyncGenerator<unknown, unknown>;

interface On {
  (event: "turn.step", hook: StepHook): unknown;
  <E extends keyof Events>(event: E, hook: Hook<E>): { catch(hook: Hook<E>): void };
}

interface Claude {
  env: {
    get(name: string): Promise<string | undefined>;
    set(name: string, value: string | undefined): Promise<unknown>;
  };
  http: {
    fetch(
      url: string,
      init: { method: string; headers: Record<string, string>; body: string; timeoutMs: number },
    ): Promise<{ status: number; ok: boolean; text: string }>;
  };
  clock: {
    sleep(ms: number): Promise<void>;
    after(ms: number, run: () => unknown): unknown;
  };
  session: {
    info(): Promise<{ transcriptPath: string }>;
    append(row: { message: { type: "user"; content: Block[] } }): Promise<unknown>;
    cwd(): Promise<string>;
  };
  prompt: { submit(prompt: { text: string; wait: boolean }): Promise<{ drop?: string }> };
  tool: {
    register(tool: {
      name: string;
      description: string;
      inputSchema: Record<string, unknown>;
      isDeferred: false;
    }): Promise<unknown>;
    call(call: { tool: "TaskStop"; task_id: string }): Promise<unknown>;
  };
  ui: { invalidate(event: "tool.offer"): void };
  agent: { list(): Promise<{ id: string; cwd: string; status: string; parentId?: string }[]> };
  fs: {
    read(path: string, range: { offset: number; length: number }): Promise<string>;
    stat(path: string): Promise<{ size: number }>;
    write(path: string, text: string): Promise<unknown>;
  };
  process: {
    run(argv: string[], how: { cwd: string }): Promise<{ exitCode: number; stdout: string }>;
  };
}

// ---- Asking the server ----

/** The server said that this session was ended. */
class Ended extends Error {}

let address: string | undefined;
let key: string | undefined;
let ended = false;
/** What the person set for them. It counts before what the agent asks for. */
const subagents: { model?: string | undefined; effort?: string | undefined } = {};

/** Longer than the server keeps a request open. */
const PATIENCE = 30_000;
/** A tool may work for a while, such as one that closes a job. */
const TOOL_PATIENCE = 240_000;

/** Lets time pass without spending what a hook may take. */
function pause($: Claude, ms: number): Promise<void> {
  return new Promise((done) => {
    $.clock.after(ms, done);
  });
}

/** Asks until it is answered. A server that is restarting costs time and nothing else. */
async function ask<T>($: Claude, path: string, body: object, signal?: AbortSignal): Promise<T> {
  const request = JSON.stringify(body);
  for (let wait = 200; ; wait = Math.min(wait * 2, 3000)) {
    if (ended) throw new Ended();
    signal?.throwIfAborted();
    try {
      const answer = await $.http.fetch(`${address}/agent/v1/${path}`, {
        method: "POST",
        headers: { authorization: `Bearer ${key}`, "content-type": "application/json" },
        body: request,
        timeoutMs: path === "tool" ? TOOL_PATIENCE : PATIENCE,
      });
      if (answer.ok) return JSON.parse(answer.text) as T;
      if (answer.status === 401) ended = true;
    } catch {
      // Nobody is there, or the answer got lost. Both pass.
    }
    if (!ended) await pause($, wait);
  }
}

/** What the server has to hear in order. Each waits for the one before it to be answered. */
let telling: Promise<unknown> = Promise.resolve();

/** `row` is what in the conversation it tells of. It has to outlive this session before the server counts on it. */
function tell<T>($: Claude, path: string, body: object, row?: string): Promise<T | undefined> {
  const told = telling
    .then(() => (row === undefined ? undefined : written($, row)))
    .then(() => ask<T>($, path, body))
    .catch(() => undefined);
  telling = told;
  return told;
}

// ---- The session ----

let brief: Brief | undefined;
/** In the place of Claude Code's own prompt, for a role that has one. */
let prompt: string | undefined;
/** A turn began before the server had answered, so this conversation's system prompt lacks the rules for good. */
let lacksRules = false;
/**
 * Tools that Claude Code may not know of and has not asked about yet: they came late, or the conversation goes on and may
 * have had fewer, as one that an older version began. Claude Code would go on listing what the conversation had until a
 * tool is called. One that was held back it lists once it has asked again.
 */
let late = new Set<string>();
/** Those that were held back. The model never gets one that Claude Code does not ask about again. */
const heldBack = new Set<string>();
/** Where the main session works. */
let folder = "";
let conversation = "";
let fetching = false;
/**
 * Done once Hopper's tools are registered, or after a while. When one of them changed, Claude Code lists none for a moment,
 * and a conversation whose turn starts in it goes on without them until a tool is called. So each prompt waits for this,
 * and so do the result of a tool call and the start of a subagent.
 */
let registered: Promise<unknown> = Promise.resolve();
let leftIsPutAway: Promise<unknown> = Promise.resolve();

/** Posts that were handed to Claude Code and have not entered a turn. */
const holding = new Map<string, string>();
/** Those of them that it would not take, since somebody pressed Escape and has not typed yet. */
const refused = new Set<string>();
/** The turn that runs, the posts that the model has read in it, and whether the model was asked anything yet. */
let turn: { id: string; posts: string[]; hasAsked: boolean } | undefined;
/** Posts that entered the conversation and that the model has not answered to. The next turn reads them. */
const unread: string[] = [];
/** Posts of the last turn, if it was cut off. They are still open when the person types what to do instead. */
let cutOff: string[] = [];
/** The last thing that the agent said. */
let said: string | undefined;

const textOf = (row: Row): string =>
  row.content
    .filter((block) => block.type === "text")
    .map((block) => block.text ?? "")
    .join("\n");

/** Puts words before the agent with its next request, without starting a turn. */
async function write($: Claude, words: string): Promise<void> {
  await $.session.append({ message: { type: "user", content: [{ type: "text", text: words }] } });
}

const PAGE = 1024 * 1024;

/** Waits until a row is in the conversation's file, which Claude Code writes a moment late. */
async function written($: Claude, row: string): Promise<void> {
  for (let left = 40; left > 0; left -= 1) {
    try {
      const { size } = await $.fs.stat(conversation);
      const offset = Math.max(size - PAGE, 0);
      if ((await $.fs.read(conversation, { offset, length: PAGE })).includes(`"uuid":"${row}"`)) {
        return;
      }
    } catch {
      // It is made with the first turn.
    }
    await pause($, 50);
  }
}

/** What of the conversation's file an agent reads. The queue that posts wait in is written down there too. */
const READ = /"type":"(user|attachment)"/;

/** Whether a post is in the conversation already. */
async function isKnown($: Claude, mark: string): Promise<boolean> {
  try {
    const { size } = await $.fs.stat(conversation);
    let rest = "";
    for (let offset = 0; offset < size; offset += PAGE) {
      const lines = (rest + (await $.fs.read(conversation, { offset, length: PAGE }))).split("\n");
      rest = lines.pop() ?? "";
      if (lines.some((line) => line.includes(mark) && READ.test(line))) {
        return true;
      }
    }
  } catch {
    // It is written with the first turn.
  }
  return false;
}

async function fetchPosts($: Claude): Promise<void> {
  while (!ended) {
    const next = await ask<Next>($, "next", { holding: [...holding.keys()] });
    if (next.kind !== "post") continue;
    if (await isKnown($, next.mark)) {
      // It entered a turn before, and the server never heard so.
      await tell($, "taken", { mark: next.mark });
      continue;
    }
    holding.set(next.mark, next.text);
    hand($, next.mark, next.text).catch(() => {});
  }
}

const REGISTERING_PATIENCE = 2000;

/** Has prompts wait for this, but not for long: a server that is away must not hold them up. */
function holdPrompts($: Claude, registering: Promise<unknown>): void {
  registered = Promise.race([registering.catch(() => {}), pause($, REGISTERING_PATIENCE)]);
}

/** The server's answer can come while a prompt waits for it. The registering that it begins is then waited for too. */
async function untilRegistered(): Promise<void> {
  let waited: unknown;
  while (waited !== registered) {
    waited = registered;
    await registered;
  }
}

/** Claude Code does not ask the adapter's own `prompt.submit` hook about what the adapter submits. */
async function submit($: Claude, text: string): Promise<{ drop?: string }> {
  await untilRegistered();
  return $.prompt.submit({ text, wait: false });
}

/** Joins the turn that runs, at its next step, or starts one. */
async function hand($: Claude, mark: string, text: string): Promise<void> {
  // After Escape it takes nothing until somebody has typed. The post then goes in with what they typed.
  const { drop } = await submit($, text);
  if (drop !== undefined && holding.has(mark)) refused.add(mark);
}

/** Hands over what was refused just before somebody typed, and so did not go in with it. */
function handAgain($: Claude): void {
  const marks = [...refused];
  refused.clear();
  for (const mark of marks) hand($, mark, holding.get(mark) ?? "").catch(() => {});
}

const LATE_RULES =
  "Hopper could not be reached when you started. These are its rules, and they hold from now on:";

/** Claude Code may ask before a turn or in it, and may take this in a request late. So it is said until it has asked. */
function askAgain($: Claude): void {
  if (heldBack.size > 0) $.ui.invalidate("tool.offer");
}

/** Says which conversation this is, and takes on what the server answers. */
async function open($: Claude, atStart = false): Promise<void> {
  // /clear can open the next conversation while this one still waits for the server.
  const own = (await $.session.info()).transcriptPath;
  conversation = own;
  folder = await $.session.cwd();
  try {
    brief = await ask<Brief>($, "session", { conversation });
  } catch {
    return;
  }
  // A program that starts with a conversation that has a file goes on with it. Not so after /clear or /resume: there, to
  // hold back can take every tool out of a request.
  const goesOn =
    atStart &&
    (await $.fs.stat(own).then(
      () => conversation === own,
      () => false,
    ));
  late = new Set(lacksRules || goesOn ? brief.tools.map(({ name }) => PREFIX + name) : []);
  const offer = ({ name, description, parameters }: Tool) =>
    $.tool.register({ name, description, inputSchema: parameters, isDeferred: false });
  const registering = Promise.all(brief.tools.map(offer));
  holdPrompts($, registering);
  await registering;
  // Before a post can start a turn that would miss it.
  if (lacksRules && brief.rules) await write($, `${LATE_RULES}\n\n${brief.rules}`);
  lacksRules = false;
  if (brief.state) await write($, brief.state);
  if (fetching) return;
  fetching = true;
  // The turn of the first post reads where the work of cut off subagents is.
  leftIsPutAway.then(() => fetchPosts($)).catch(() => {});
}

/** Waits for the conversation that follows one that was left, since nothing tells of its start. */
async function openNext($: Claude): Promise<void> {
  for (let left = 100; left > 0; left -= 1) {
    await pause($, 100);
    if ((await $.session.info()).transcriptPath !== conversation) return open($);
  }
}

async function start($: Claude): Promise<void> {
  address = await $.env.get("HOPPER_SERVER");
  key ??= await $.env.get("HOPPER_KEY");
  if (!address || !key) return;
  // The agent's own commands have no use for it, and `env` would print it into the conversation.
  await $.env.set("HOPPER_KEY", undefined);
  subagents.model = (await $.env.get("HOPPER_SUBAGENT_MODEL")) || undefined;
  subagents.effort = (await $.env.get("HOPPER_SUBAGENT_EFFORT")) || undefined;
  const path = await $.env.get("HOPPER_PROMPT");
  if (path) prompt = await $.fs.read(path, { offset: 0, length: (await $.fs.stat(path)).size });
  folder = await $.session.cwd();
  // Work is saved also while no server answers. Outside git there is none.
  leftIsPutAway = putAwayLeft($).catch(() => {});
  await open($, true);
}

/** Where the agent stands, since its conversation was shortened. A server that is away must not hold it up for long. */
async function remind($: Claude): Promise<void> {
  const reminded = tell<{ text: string | null }>($, "compacted", {}).then(async (reminder) => {
    if (reminder?.text) await write($, reminder.text);
  });
  await Promise.race([reminded, pause($, 2000)]);
}

// ---- Changing files ----

const isInside = (path: string, parent: string): boolean =>
  path === parent || path.startsWith(`${parent}/`);

const ABOUT_RULES =
  "The code rules have something to say about this edit. It stands. Put it right if you agree. If a rule does not fit " +
  "here, leave the code and go on.";

const HOW_TO_DELEGATE =
  'Give a subagent that changes files of the repository isolation "worktree": without it, it works in your own folder, ' +
  "and two that change the same files at once undo each other's work. A copy starts from your last commit, so commit " +
  "first what it has to know of, and have it commit its work. You are told which branch has its changes, and they reach " +
  "yours only when you merge it.";

/** The copies that subagents work in, by their ids. */
const copies = new Map<string, string>();

// ---- What subagents leave ----

async function git($: Claude, cwd: string, ...args: string[]): Promise<string> {
  const { exitCode, stdout } = await $.process.run(["git", ...args], { cwd });
  if (exitCode !== 0) throw new Error(`git ${args[0]} failed`);
  return stdout.trim();
}

/** The copies that this session made. */
const made = new Set<string>();

/** Where the copies are made for whoever works in `from`. The recipe says the same to the server. */
async function copiesIn($: Claude, from: string): Promise<string> {
  return `${await git($, from, "rev-parse", "--show-toplevel")}/.claude/worktrees`;
}

/** Has the commit that a copy began at. git keeps this folder for the copy and deletes it with the copy. */
async function startFile($: Claude, copy: string): Promise<string> {
  return `${await git($, copy, "rev-parse", "--absolute-git-dir")}/hopper-start`;
}

/** Nothing for a copy that was made before this was written down. It then counts as changed. */
async function startOf($: Claude, copy: string): Promise<string | undefined> {
  try {
    return await $.fs.read(await startFile($, copy), { offset: 0, length: 100 });
  } catch {
    return undefined;
  }
}

/**
 * Makes a subagent's copy where Claude Code makes them for an ordinary repository. In a git worktree, as every agent of
 * Hopper has one, it would make them in the person's own folder, and then refuse to write there.
 */
async function isolate($: Claude, from: string, name: string): Promise<{ path: string }> {
  const flat = name.replaceAll("/", "+");
  const parent = await copiesIn($, from);
  const copy = { path: `${parent}/${flat}`, vcs: "hopper", branch: `worktree-${flat}` };
  if (made.has(copy.path)) return copy;
  // Or the copies would pass for changes of the agent's.
  await $.fs.write(`${parent}/.gitignore`, "*\n");
  const start = await git($, from, "rev-parse", "HEAD");
  await git($, from, "worktree", "add", "-q", "-b", copy.branch, copy.path, start);
  made.add(copy.path);
  await $.fs.write(await startFile($, copy.path), start);
  return copy;
}

/** Whether git can say who commits. On a new machine nobody may have told it, and then it refuses to commit. */
async function knowsWho($: Claude, copy: string): Promise<boolean> {
  try {
    return (await git($, copy, "var", "GIT_AUTHOR_IDENT")) !== "";
  } catch {
    return false;
  }
}

const LEFT = "What a subagent left";
const NAME = "user.name=Hopper";
const EMAIL = "user.email=hopper@localhost";

/**
 * Puts what a subagent did not commit on its branch, which outlives the copy. The person commits it, or else Hopper, and
 * nobody's key has to sign it. The server does the same when the agent closes (`crates/host/src/git/subagents.rs`).
 */
async function commit($: Claude, copy: string): Promise<void> {
  if ((await git($, copy, "status", "--porcelain")) === "") return;
  await git($, copy, "add", "--sparse", "-A");
  const who = (await knowsWho($, copy)) ? [] : ["-c", NAME, "-c", EMAIL];
  const argv = ["git", ...who, "commit", "-q", "--no-verify", "--no-gpg-sign", "-m", LEFT];
  const { exitCode } = await $.process.run(argv, { cwd: copy });
  if (exitCode !== 0) throw new Error("git commit failed");
}

/** The copies in a folder, the innermost first: a subagent's own subagent has its copy inside the other's. */
async function copiesBelow($: Claude, parent: string): Promise<string[]> {
  const listed = (await git($, folder, "worktree", "list", "--porcelain")).split("\n\n");
  // git still lists one whose folder somebody deleted.
  const there = listed.filter((each) => !each.includes("\nprunable"));
  const paths = there.map((each) => (each.split("\n")[0] ?? "").slice("worktree ".length));
  return paths
    .filter((path) => path.startsWith(`${parent}/`))
    .sort((one, other) => other.length - one.length);
}

const nameOf = (copy: string): string => copy.slice(copy.lastIndexOf("/") + 1);

async function isIn($: Claude, commit: string, later: string): Promise<boolean> {
  const argv = ["git", "merge-base", "--is-ancestor", commit, later];
  return (await $.process.run(argv, { cwd: folder })).exitCode === 0;
}

/** The branch that a folder is on, or nothing. */
const branchAt = ($: Claude, at: string): Promise<string> =>
  git($, at, "symbolic-ref", "-q", "HEAD").catch(() => "");

/** Deletes a branch that is still at this commit. Git refuses one that any folder is on. */
async function drop($: Claude, branch: string, tip: string): Promise<boolean> {
  try {
    if ((await git($, folder, "rev-parse", `refs/heads/${branch}`)) !== tip) return false;
    await git($, folder, "branch", "-q", "-D", branch);
    return true;
  } catch {
    return false;
  }
}

/** Takes a copy away when a branch has all of it, and says where its work is. */
async function put($: Claude, copy: string): Promise<string | undefined> {
  const kept: string[] = [];
  try {
    await commit($, copy);
    const branch = await git($, copy, "symbolic-ref", "--short", "HEAD");
    const end = await git($, copy, "rev-parse", "HEAD");
    const start = await startOf($, copy);
    const own = `worktree-${nameOf(copy)}`;
    const tip = await git($, copy, "rev-parse", "-q", "--verify", `refs/heads/${own}`).catch(
      () => "",
    );
    // Doubt keeps a branch and tells of it: that costs the agent a glance, and a branch deleted wrongly costs work. So
    // only the one made with the copy may go, when it is untouched or in the history of another branch that the agent is
    // on. A commit that the agent only looks at, on the subagent's branch or on none, is not in its history.
    const from = await branchAt($, copy.slice(0, copy.lastIndexOf("/.claude/worktrees/")));
    const isOther = from !== "" && ![own, branch].includes(from.slice("refs/heads/".length));
    const isDone = async (commit: string) =>
      commit === start || (isOther && (await isIn($, commit, from)));
    const isSpare = tip !== "" && (await isDone(tip));
    if (!(await isDone(end))) kept.push(branch);
    const isTold = tip === "" || (kept.length > 0 && (await isIn($, tip, end)));
    // One that could not be put away would go with this one.
    if ((await copiesBelow($, copy)).length > 0) throw new Error("another copy is inside");
    // Twice, since Claude Code may not have unlocked it yet.
    await git($, folder, "worktree", "remove", "--force", "--force", copy);
    made.delete(copy);
    if (!(isSpare && (await drop($, own, tip))) && !isTold) kept.push(own);
  } catch {
    return `What it changed is only in ${copy}. Commit it there, and merge what you want to keep.`;
  }
  const told = kept.map(
    (branch) =>
      `What it changed is committed on the branch ${branch}, and is not in your folder. If it has not gone out in a ` +
      `pull request, look at it and merge what you want to keep: git merge --squash ${branch}`,
  );
  return told.length > 0 ? told.join("\n\n") : undefined;
}

/** What came of each copy that is put away or about to be. The turn's end and the subagent's own can both ask. */
const putAway = new Map<string, Promise<string | undefined>>();

/** Where the work of each subagent is whose copy was put away, by its id. */
const saved = new Map<string, string>();

/** Takes the copy of a subagent away once nothing works in it any more, and says where its work is. */
async function putAwayOf($: Claude, agentId: string): Promise<string | undefined> {
  const copy = copies.get(agentId);
  if (copy === undefined) return putAway.get(agentId);
  const { agents, commands } = await running($);
  const isIts = agents.some((each) => each.parentId === agentId);
  if (isIts || commands.some((id) => started.get(id) === agentId)) return undefined;
  const where = putAway.get(agentId) ?? putWithInner($, agentId, copy);
  putAway.set(agentId, where);
  return where;
}

/** Its own subagents have their copies inside its copy, which cannot go before them. */
async function putWithInner($: Claude, agentId: string, copy: string): Promise<string | undefined> {
  const inner = [...copies].filter(([id, each]) => id !== agentId && isInside(each, copy));
  for (const [id] of inner) await putAwayOf($, id);
  const where = await put($, copy);
  if (where !== undefined) saved.set(agentId, where);
  copies.delete(agentId);
  return where;
}

/**
 * Puts away the copies of subagents that were cut off with an earlier session, and tells the agent without starting a
 * turn. That session had no time for it, or no warning. Nothing of it runs any more, and only the disk knows of them.
 */
async function putAwayLeft($: Claude): Promise<void> {
  for (const copy of await copiesBelow($, await copiesIn($, folder))) {
    // Somebody at the terminal can be quicker than this. Those with other names are not a subagent's.
    if (made.has(copy) || !nameOf(copy).startsWith("agent-")) continue;
    const where = await put($, copy);
    if (where === undefined) continue;
    const id = nameOf(copy).slice("agent-".length);
    await write(
      $,
      `Your subagent ${id} had not finished when your program was ended, and it does not go on, so its work may be ` +
        `half done. ${where}`,
    );
  }
}

// ---- What goes on beside the turn ----

/** Commands in the background whose end nobody has read of, and the subagent that started each. */
const started = new Map<string, string | undefined>();

/**
 * How long a command may go on. An agent counts as working until its last one has ended, and what waits for an agent at
 * rest, such as a reminder, would wait for good behind one that never ends.
 */
const LONGEST = 3_600_000;

const GOES_ON = ["pending", "running", "waiting"];

async function running($: Claude) {
  const agents = (await $.agent.list()).filter((each) => GOES_ON.includes(each.status));
  // Those of a subagent end with it, and then nobody is told.
  const isThere = (id: string | undefined) =>
    id === undefined || agents.some((each) => each.id === id);
  const commands = [...started].filter(([, by]) => isThere(by)).map(([id]) => id);
  return { agents, commands };
}

const stop = ($: Claude, id: string) =>
  $.tool.call({ tool: "TaskStop", task_id: id }).catch(() => {});

/** Remembers a command that goes on in the background, and ends it when it has done so for too long. */
function mind($: Claude, id: string, by: string | undefined): void {
  started.set(id, by);
  $.clock.after(LONGEST, () => endLate($, id, by).catch(() => {}));
}

/** Claude Code tells nobody of what the adapter ends. A subagent would wait for its command for good, so it ends too. */
async function endLate($: Claude, id: string, by: string | undefined): Promise<void> {
  if (!(await running($)).commands.includes(id)) return;
  await stop($, id);
  if (by !== undefined) await stop($, by);
  started.delete(id);
  const where = by === undefined ? undefined : await putAwayOf($, by);
  const [what, were] =
    by === undefined ? ["A command", "was"] : ["A subagent and its command", "were"];
  const words =
    `${what} that you left in the background ran for an hour and ${were} ended: ${by ?? id}. Start it again if you ` +
    "still need it.";
  await submit($, where ? `${words}\n\n${where}` : words);
}

/** Claude Code tells of each end in the conversation of whoever started it. */
function hearOfEnds(text: string): void {
  if (!text.includes("<status>")) return;
  for (const [, id] of text.matchAll(/<task-id>([^<]+)<\/task-id>/g)) started.delete(id ?? "");
}

/** What Escape ended, until Claude Code tells of its end. */
const cut = new Set<string>();

/**
 * How the start of each subagent was answered: with its report, or with word that a notice of its end will come. Of one
 * that was waited for when Escape came, Claude Code tells nothing.
 */
const answered = new Map<string, "report" | "notice">();

/**
 * Puts right what Claude Code says of an end. It names a subagent's folder, which is gone by then, and not what to do
 * with the branch. And it would start a turn, also after Escape, when the person wants none.
 */
async function endOf($: Claude, text: string): Promise<{ text: string; isCut: boolean }> {
  const id = text.match(/<task-id>([^<]+)<\/task-id>/)?.[1] ?? "";
  const isCut = cut.delete(id);
  if (isCut) await stopping;
  const where = await putAwayOf($, id);
  // Its copy is still there, or it never had one.
  if (copies.has(id) || !putAway.has(id)) return { text, isCut };
  const rest = text.replace(/\n?<worktree>.*?<\/worktree>/s, "");
  const isTold = where === undefined || rest.includes(where);
  return { text: isTold ? rest : `${rest}\n\n${where}`, isCut };
}

let stopping: Promise<void> = Promise.resolve();

/** Ends all that a stopped turn would leave running, and puts the copies away. */
async function stopAll($: Claude): Promise<void> {
  const { agents, commands } = await running($);
  const ids = [...commands, ...agents.map((each) => each.id)];
  for (const id of ids) cut.add(id);
  // One that has just ended by itself cannot be stopped.
  await Promise.all(ids.map((id) => stop($, id)));
  for (const id of commands) started.delete(id);
  for (const id of [...copies.keys()]) await putAwayOf($, id);
  // Escape can cut off the saving too, and then nobody reads the report. So a copy that is still there is told of.
  // Where the agent's folder is outside git, none is found from here, and the rest is told all the same.
  const listed = copiesIn($, folder).then((parent) => copiesBelow($, parent));
  const left = await listed.catch(() => []);
  const isLeft = (id: string) => left.some((copy) => nameOf(copy) === `agent-${id}`);
  const untold = [...saved].filter(
    ([id]) => !answered.has(id) || (answered.get(id) === "report" && isLeft(id)),
  );
  saved.clear();
  for (const [id, where] of untold) {
    await write(
      $,
      `Your subagent ${id} had not finished when your turn was stopped, and it does not go on, so its work may be ` +
        `half done. ${where}`,
    );
  }
}

/** Says why a step cannot end yet, or nothing. A check puts the files back as they were when it began. */
async function unended($: Claude): Promise<string | undefined> {
  const { agents, commands } = await running($);
  const ids = [...agents.map((each) => each.id), ...commands];
  if (ids.length === 0) return undefined;
  return (
    `The step has not ended, since this still runs in the background: ${ids.join(", ")}. What it writes here during ` +
    "the check would be undone. End your turn to wait for it, or end it with TaskStop. Then end the step again."
  );
}

// ---- Tools ----

const PREFIX = "mcp__hopper__";

/** Says which field a call left out, or nothing. Claude Code lets such a call through, and to the server it looks like
 * one of a session that began before there was that field. */
function missing(name: string, input: Record<string, unknown>): string | undefined {
  const required = brief?.tools.find((tool) => tool.name === name)?.parameters["required"];
  const absent = Array.isArray(required) && required.find((field) => input[field] === undefined);
  return absent ? `${name} was not called: missing field \`${absent}\`` : undefined;
}

async function callTool(
  $: Claude,
  event: Events["tool.call"][0],
  signal: AbortSignal,
): Promise<ToolAnswer> {
  // The server learns first what the agent has read, so that what it writes now counts as an answer to that.
  await telling;
  const { tool, tool_use_id, agentId, requestMeta: _, ...input } = event;
  const name = tool.slice(PREFIX.length);
  const early = missing(name, input) ?? (name === "end_step" ? await unended($) : undefined);
  if (early !== undefined) return { deny: early };
  const call = {
    call: tool_use_id,
    name,
    arguments: input,
    by_subagent: agentId !== undefined,
  };
  const result = await ask<{ text: string; failed: boolean }>($, "tool", call, signal);
  return result.failed ? { deny: result.text } : { result: result.text };
}

export function register(on: On): void {
  on("session.start", async ($, event, next) => {
    const started = await next(event);
    await start($);
    return started;
  });

  on("session.end", async ($, event, next) => {
    late.clear();
    if (event.reason === "clear" || event.reason === "resume") holdPrompts($, openNext($));
    // It may start itself again, with this environment.
    else await $.env.set("HOPPER_KEY", key);
    return next(event);
  });

  on("prompt.compose", async (_, event, next) => {
    const { sections } = await next(event);
    const ours = (id: string, text: string | null | undefined) =>
      text ? [{ id: `hopper:${id}`, text, scope: "session" }] : [];
    const role = ours("role", prompt);
    return { sections: [...(role.length > 0 ? role : sections), ...ours("rules", brief?.rules)] };
  });

  // Claude Code puts the whole prompt of a hook before what the hook found, twice. The code rules are in that prompt.
  on("prompt.attachment", (_, event, next) => {
    const found = event.text.split("\n</call>]: ")[1];
    if (event.origin.kind !== "hook" || found === undefined) return next(event);
    return next({ ...event, text: `${ABOUT_RULES}\n\n${found}` });
  });

  on("prompt.submit", async ($, event, next) => {
    await untilRegistered();
    if (event.origin.kind === "task-notification") {
      const { text, isCut } = await endOf($, event.text);
      if (!isCut) return next({ ...event, text });
      await write($, text);
      return { drop: "The person stopped the turn" };
    }
    if (event.origin.kind !== "composer" || refused.size === 0) return next(event);
    const words = [...refused].map((mark) => holding.get(mark) ?? "");
    return next({ ...event, context: [...(event.context ?? []), ...words] });
  });

  on("turn.start", ($, event, next) => {
    if (event.agentId === undefined) {
      askAgain($);
      turn = { id: event.turnId, posts: [], hasAsked: false };
      lacksRules ||= brief === undefined;
    }
    return next(event);
  });

  on("session.append", ($, event, next) => {
    if (event.origin.kind === "task-notification") hearOfEnds(textOf(event.message));
    // After a late answer a turn may be running. What comes of each tool call passes here, also of a call that failed, and
    // the tools for the next request are listed after it.
    const isResult = event.message.content.some((block) => block.type === "tool_result");
    const go = () => (isResult ? untilRegistered().then(() => next(event)) : next(event));
    if (event.agentId !== undefined || event.door === "queue") return go();
    if (event.message.type === "assistant") {
      turn?.posts.push(...unread.splice(0));
      said = event.uuid;
    } else {
      const text = textOf(event.message);
      const marks = [...holding.keys()].filter((mark) => text.includes(mark));
      if (marks.length === 0 && event.origin.kind === "composer" && event.door !== "command") {
        unread.push(...cutOff.splice(0));
      }
      unread.push(...marks);
      for (const mark of marks) {
        refused.delete(mark);
        // Held until the server knows, or it would hand the post out again.
        tell($, "taken", { mark }, event.uuid).then(() => holding.delete(mark));
      }
    }
    return go();
  });

  on("turn.complete", ($, event, next) => {
    if (event.agentId !== undefined || !turn) return next(event);
    const how =
      event.reason === "aborted" ? "stopped" : event.reason === "answer" ? "finished" : "failed";
    const answer = how === "finished" ? event.answer.trim() : "";
    const end = { turn: turn.id, posts: turn.posts, how, answer: answer === "" ? null : answer };
    tell($, "turn-ended", end, said);
    cutOff = how === "finished" ? [] : [...turn.posts];
    turn = undefined;
    if (how === "finished") handAgain($);
    if (how === "stopped") stopping = stopAll($).catch(() => {});
    return next(event);
  });

  on("session.compact", async ($, event, next) => {
    const done = await next(event);
    const isOurs = event.agentId === undefined && event.trigger !== "precompute";
    if (isOurs && done.skip === undefined) await remind($);
    return done;
  });

  on("agent.spawn", async (_, event, next) => {
    await untilRegistered();
    const { model } = subagents;
    return next(model === undefined ? event : { ...event, model });
  });

  // Claude Code names a subagent's copy and its branch, and nothing of what to do with them.
  on("agent.report", async ($, event, next) => {
    const report = await next(event);
    const where = await putAwayOf($, event.agentId);
    if (where === undefined || report.text === undefined) return report;
    return { ...report, text: `${report.text}\n\n${where}` };
  });

  on("turn.step", async function* ($, event, next) {
    if (event.agentId === undefined) {
      askAgain($);
      if (turn) turn.hasAsked = true;
    }
    const { effort } = subagents;
    const isSet = event.agentId !== undefined && effort !== undefined;
    return yield* next(isSet ? { ...event, effort } : event);
  });

  on("tool.offer", async ($, event, next) => {
    // The plugins that Claude Code brings itself are for a person who looks on: charts, themes, help with plugins.
    if (event.provider.plugin.startsWith("cc-plugin-")) return { isOffered: false };
    const tool = brief?.tools.find((each) => PREFIX + each.name === event.tool);
    if (event.agentId !== undefined && tool && !tool.for_subagents) return { isOffered: false };
    if (event.agentId !== undefined || event.for !== "list") return next(event);
    // Only this answer may cost the conversation its prompt cache.
    if (heldBack.delete(event.tool)) return { ...(await next(event)), breakPromptCache: true };
    if (!late.delete(event.tool) || turn?.hasAsked) return next(event);
    heldBack.add(event.tool);
    // Now, since what the turn's start asks for can come too late for its first request.
    $.ui.invalidate("tool.offer");
    return { isOffered: false };
  });

  on("tool.call", async ($, event, next) => {
    if (event.tool.startsWith(PREFIX)) return callTool($, event, next.signal);
    const done = await next(event);
    const { backgroundTaskId, agentId, isAsync } = (done.result ?? {}) as {
      backgroundTaskId?: string;
      agentId?: string;
      isAsync?: boolean;
    };
    if (backgroundTaskId !== undefined) mind($, backgroundTaskId, event.agentId);
    if (event.tool === "Agent" && agentId !== undefined) {
      answered.set(agentId, isAsync ? "notice" : "report");
    }
    if (event.tool === "TaskStop" && done.deny === undefined) started.delete(`${event.task_id}`);
    return done;
  }).catch(() => ({ deny: "Hopper could not check this call. Try it again." }));

  on("tool.describe", async (_, event, next) => {
    const said = await next(event);
    if (event.tool !== "Agent") return said;
    return { ...said, description: `${said.description}\n\n${HOW_TO_DELEGATE}` };
  });

  on("vcs.isolate", async ($, event, next) => {
    if (event.for !== "agent" || event.agentId === undefined) return next(event);
    const made = await isolate($, event.from, event.name);
    copies.set(event.agentId, made.path);
    putAway.delete(event.agentId);
    return made;
  }).catch(() => ({ deny: "No copy could be made. That needs a git repository with a commit." }));
}
