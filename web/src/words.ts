import type {
  Agent,
  AgentId,
  AgentState,
  Blueprint,
  CloseReason,
  Conversation,
  Person,
  Routine,
  SeenHolder,
  Ticket,
  TicketAction,
  TicketState,
  TryAgain,
  UpdateKind,
  WaitsFor,
  Weekday,
} from "./wire";

export function personName(person: Person): string {
  switch (person.kind) {
    case "human":
      return "You";
    case "program":
      return "Hopper";
    case "foreman":
      return "Foreman";
    case "operator":
      return person.job.name;
  }
}

/** Those agents as part of a sentence, the Foreman first: "the Foreman, kestrel and merlin". */
export function named(agents: Pick<Agent, "person">[]): string {
  const foremanFirst = [...agents].sort(
    (a, b) => Number(b.person.kind === "foreman") - Number(a.person.kind === "foreman"),
  );
  const names = foremanFirst.map(({ person }) =>
    person.kind === "foreman" ? "the Foreman" : personName(person),
  );
  const last = names.pop() ?? "";
  return names.length > 0 ? `${names.join(", ")} and ${last}` : last;
}

/** Why something did not work, in words for the person. */
export const whyOf = (error: unknown, otherwise = "That did not work. Try again."): string =>
  error instanceof Error ? error.message : otherwise;

/** Two entries by the same one can stand under one name. */
export function samePerson(one: Person, other: Person): boolean {
  if (one.kind === "human" || one.kind === "program") return one.kind === other.kind;
  return "agent_id" in other && one.agent_id === other.agent_id;
}

/** The channel that every worksite has and keeps. */
export const GENERAL = "general";

export type Channel = Extract<Conversation, { kind: "channel" }>;

/** The channels alone, in the order they are shown. The catch-all is always in the same spot. */
export function channelsIn(conversations: readonly Conversation[]): Channel[] {
  const channels = conversations.filter((one) => one.kind === "channel");
  return [
    ...channels.filter((one) => one.name === GENERAL),
    ...channels.filter((one) => one.name !== GENERAL),
  ];
}

export const agentId = (person: Person): AgentId | null =>
  "agent_id" in person ? person.agent_id : null;

export const STATES: readonly TicketState[] = [
  "new",
  "ready",
  "claimed",
  "blocked",
  "done",
  "closed",
];

export const stateNames: Record<TicketState, string> = {
  new: "New",
  ready: "Ready",
  claimed: "Claimed",
  blocked: "Blocked",
  done: "Done",
  closed: "Closed",
};

export const reasonNames: Record<CloseReason, string> = {
  merged: "Merged",
  completed: "Completed",
  dropped: "Dropped",
};

/** What an entry did to its ticket, after the name of whoever did it. */
export const changeWords: Record<UpdateKind, string> = {
  filed: "filed this ticket",
  promote: "made it ready",
  rerank: "moved it in the queue",
  claim: "claimed it",
  takeover: "took it over",
  block: "reported it blocked",
  done: "finished it",
  release: "released it",
  release_session_end: "let go of it because the session ended",
  return: "sent it back to ready",
  close: "closed it",
};

export type ActionName = TicketAction["action"];

/** Something the person can do, and the button for it. */
interface Offer<Action> {
  action: Action;
  name: string;
  /** Without one the server refuses. */
  needsText: boolean;
}

export type TicketOffer = Offer<ActionName>;

const offer = <Action extends string>(
  action: Action,
  name: string,
  needsText = false,
): Offer<Action> => ({ action, name, needsText });

/**
 * What the person can do with a ticket as it was last read. It only decides which buttons there are: the server
 * decides whether an action goes through.
 */
export function offersFor(ticket: Pick<Ticket, "state" | "holder">): TicketOffer[] {
  const own = ticket.holder?.kind === "human";
  const close = offer("close", "Close");
  switch (ticket.state) {
    case "new":
      return [offer("promote", "Make ready"), close];
    case "ready":
      return [offer("claim", "Claim"), offer("rerank", "Move in the queue"), close];
    case "claimed":
    case "blocked":
      if (!own) return [close];
      return [
        offer("finish", "Finish", true),
        ticket.state === "claimed"
          ? offer("block", "Report blocked", true)
          : offer("claim", "Pick up again"),
        offer("release", "Release", true),
        close,
      ];
    case "done":
      return [close, offer("return", "Send back")];
    case "closed":
      return [];
  }
}

/** The words are the ones that its terminal goes by, so both say the same. */
export const agentStates: Record<Agent["state"], string> = {
  starting: "Starting",
  idle: "Idle",
  working: "Working",
  done: "Done",
  blocked: "Blocked",
  failed: "Failed",
  unknown: "Unknown",
  ended: "Not running",
  stopped: "Stopped",
  closed: "Closed",
};

const waits: Record<WaitsFor, string> = {
  permission: "It asks for permission at its terminal.",
  question: "It asks a question at its terminal.",
  sign_in: "It needs a sign-in at its terminal.",
  unsaid: "It waits for a person at its terminal.",
};

/** What is said of a Foreman that Hopper starts again by itself. */
function comesBack(why: string, { tries, at }: TryAgain): string {
  const next = `${why.replace(/\.$/, "")}. Hopper starts it again by itself, next at ${clock(at)}.`;
  return tries > 0 ? `${next} It has tried ${counted(tries, "time")} so far.` : next;
}

/** What there is to say about its state, or `null`. */
export function agentLine(agent: Agent): string | null {
  switch (agent.state) {
    case "starting":
      return agent.line;
    case "blocked":
      return `${waits[agent.on]} ${agent.line}`.trim();
    case "failed":
      return agent.line;
    case "unknown":
      return "Nobody can tell what it is doing right now.";
    case "ended":
      return agent.again ? comesBack(agent.why, agent.again) : agent.why;
    case "stopped":
      return "You stopped it. Restart goes on in the same conversation.";
    case "closed":
      return agent.note;
    default:
      return null;
  }
}

/** What there is to say of an agent that runs with what an older version gave it, or `null`. It is no fault. */
export const outdatedLine = ({ outdated }: Pick<Agent, "outdated">) =>
  outdated ? "Started before the last upgrade. Restart it to get the new version." : null;

/** Whether it is a Foreman that was not closed. A worksite has one at a time. */
export const leadsFloor = ({ person, state }: Pick<Agent, "person" | "state">) =>
  person.kind === "foreman" && state !== "closed";

/** A word as a shell reads it, quoted when it needs to be. */
const quoted = (word: string) =>
  /^[\p{L}\p{N}/._+@][\p{L}\p{N}/._+@-]*$/u.test(word)
    ? word
    : `'${word.replaceAll("'", "'\\''")}'`;

/** What opens an agent in a terminal, on the machine that Hopper runs on. */
export function terminalCommand({ person, worksite }: Pick<Agent, "person" | "worksite">): string {
  return person.kind === "operator"
    ? `hopper open ${quoted(person.job.name)}`
    : `cd ${quoted(worksite)} && hopper open`;
}

/** Whether an agent cannot go on by itself, so that somebody should look at it. */
export const isStuck = ({ state }: Pick<Agent, "state">) =>
  state === "blocked" || state === "failed";

/** What the head of a worksite in the side bar says of its agents. */
export interface WorksiteHead {
  /** The state the word and the dot show, or `null` when there is no Foreman to show and nobody works. */
  state: Agent["state"] | null;
  /** The agent a press leads to: the one stuck agent when there is exactly one, else the Foreman. */
  target: Agent | null;
  /** Who the state is about, for a hover and a screen reader: "Foreman idle, 3 Jobs working". */
  about: string;
}

/**
 * What a worksite's head shows for all its agents that are not closed, the first rule that holds: one that is stuck,
 * since it waits for the person; one that works or starts; otherwise the Foreman's own state.
 */
export function worksiteHead(agents: readonly Agent[]): WorksiteHead {
  const live = agents.filter((agent) => agent.state !== "closed");
  const foreman = live.find(leadsFloor) ?? null;
  const stuck = live.filter(isStuck);
  const working = (agent: Agent) => agent.state === "working" || agent.state === "starting";
  const jobs = (test: (agent: Agent) => boolean) =>
    live.filter((agent) => agent.person.kind === "operator" && test(agent));
  const jobsStuck = jobs(isStuck);
  const jobsWorking = jobs(working).length;
  const lower = (agent: Agent) => agentStates[agent.state].toLowerCase();

  let state: WorksiteHead["state"] = null;
  if (stuck.length > 0)
    state = stuck.some((agent) => agent.state === "failed") ? "failed" : "blocked";
  else if (live.some(working)) state = "working";
  else if (foreman && foreman.state !== "ended") state = foreman.state;

  const parts = [foreman ? `Foreman ${lower(foreman)}` : "No Foreman"];
  const oneJob = jobsStuck.length === 1 ? jobsStuck[0] : undefined;
  if (oneJob) parts.push(`${personName(oneJob.person)} ${lower(oneJob)}`);
  else if (jobsStuck.length > 1)
    parts.push(`${counted(jobsStuck.length, "Job")} blocked or failed`);
  if (jobsWorking > 0) parts.push(`${counted(jobsWorking, "Job")} working`);

  const alone = stuck.length === 1 ? stuck[0] : undefined;
  return { state, target: alone ?? foreman, about: parts.join(", ") };
}

export type AgentOffer = "stop" | "restart" | "close";

/** Which buttons there are for an agent. The server decides whether one goes through. */
export function agentOffers(agent: AgentState): AgentOffer[] {
  switch (agent.state) {
    case "closed":
      return [];
    case "ended":
      // Stop keeps one down that Hopper would start again.
      return agent.again ? ["stop", "restart", "close"] : ["restart", "close"];
    case "stopped":
      return ["restart", "close"];
    default:
      return ["stop", "restart", "close"];
  }
}

/** Who held a ticket when it was last read, as an assignment names them. */
export function seenHolder(holder: Person | null): SeenHolder | null {
  switch (holder?.kind) {
    case "human":
      return { kind: "human" };
    case "foreman":
      return { kind: "foreman", agent_id: holder.agent_id };
    case "operator":
      return { kind: "operator", job_id: holder.job.id };
    default:
      return null;
  }
}

const time = new Intl.DateTimeFormat("en-GB", { hour: "2-digit", minute: "2-digit" });
const day = new Intl.DateTimeFormat("en-GB", { weekday: "long", day: "numeric", month: "long" });
const full = new Intl.DateTimeFormat("en-GB", { dateStyle: "medium", timeStyle: "short" });

export const clock = (at: number) => time.format(at);
export const fullTime = (at: number) => full.format(at);

/** How long ago it was, as short as can be. */
export function agoWords(at: number, now = Date.now()): string {
  const minutes = Math.round((now - at) / 60_000);
  if (minutes < 1) return "now";
  if (minutes < 60) return `${minutes} min`;
  const hours = Math.round(minutes / 60);
  return hours < 48 ? `${hours} h` : `${Math.round(hours / 24)} d`;
}

const midnight = (at: number) => new Date(at).setHours(0, 0, 0, 0);
export const sameDay = (one: number, other: number) => midnight(one) === midnight(other);

export function dayName(at: number, now: number): string {
  if (sameDay(at, now)) return "Today";
  if (sameDay(at, midnight(now) - 1)) return "Yesterday";
  return day.format(at);
}

/** When something was last looked at: the time, and before today the day with it. `short` has the day alone. */
export function asOf(at: number, now: number): { short: string; whole: string } {
  if (sameDay(at, now)) return { short: clock(at), whole: clock(at) };
  const name = dayName(at, now);
  const short = name === "Yesterday" ? "yesterday" : name;
  return { short, whole: `${short}, ${clock(at)}` };
}

export type Spent =
  | { how: "running" | "took"; ms: number }
  /** The server ended while it ran, or the check is from before times were kept. */
  | { how: "cut off" | "not kept" };

/** One run of a check. `run` is its place among all runs of its step, where a look that was cut off has two. */
export type CheckRun = { step: number; look: number; run: number; spent: Spent };

/**
 * Every run of every check of a blueprint, as the server counts them too: a run that was cut off and its run again are
 * the same look. Steps and looks are counted from 1.
 */
export function checkRuns(blueprint: Blueprint, now: number): CheckRun[] {
  const open = blueprint.steps.findIndex((step) => step.ended === null);
  return blueprint.steps.flatMap(({ checks }, at) => {
    const numbers = [...new Set(checks.map((run) => run.number))];
    return checks.map((run, index) => {
      const running =
        blueprint.stage === "checking" &&
        blueprint.check === run.number &&
        open === at &&
        index === checks.length - 1;
      const { started_at: from, ended_at: to } = run;
      const spent: Spent =
        from === null
          ? { how: "not kept" }
          : to !== null
            ? { how: "took", ms: Math.max(0, to - from) }
            : running
              ? { how: "running", ms: Math.max(0, now - from) }
              : { how: "cut off" };
      return { step: at + 1, look: numbers.indexOf(run.number) + 1, run: index + 1, spent };
    });
  });
}

const minutes = (ms: number) => {
  const count = Math.floor(ms / 60_000);
  if (count === 0) return "under a minute";
  return count === 1 ? "1 minute" : `${count} minutes`;
};

export function spentWords(spent: Spent): string {
  switch (spent.how) {
    case "running":
      return `running for ${minutes(spent.ms)}`;
    case "took":
      return `took ${minutes(spent.ms)}`;
    case "cut off":
      return "cut off when the server ended";
    case "not kept":
      return "its time was not kept";
  }
}

/** How long a call took, to the second. */
export function lengthWords(ms: number): string {
  const seconds = Math.floor(Math.max(0, ms) / 1000);
  if (seconds === 0) return "under 1s";
  const minutes = Math.floor(seconds / 60);
  return minutes === 0 ? `${seconds}s` : `${minutes}m ${seconds % 60}s`;
}

/** Labels as typed: separated by commas or spaces. The server says what is wrong with one. */
export const readLabels = (text: string): string[] => text.split(/[\s,]+/).filter(Boolean);

/** Ticket numbers as typed, such as `#5, 7`. Throws in words the person can act on. */
export function readNumbers(text: string): number[] {
  return text
    .split(/[\s,]+/)
    .filter(Boolean)
    .map((word) => {
      const digits = /^#?([1-9]\d{0,8})$/.exec(word)?.[1];
      if (!digits) throw new Error("Write tickets as their numbers, such as 5, 7.");
      return Number(digits);
    });
}

const WEEK: readonly Weekday[] = [
  "monday",
  "tuesday",
  "wednesday",
  "thursday",
  "friday",
  "saturday",
  "sunday",
];

/** The days of a routine, such as `Every day` or `Mondays and Fridays`. */
export function routineDays(days: readonly Weekday[]): string {
  const on = WEEK.filter((one) => days.includes(one));
  const is = (some: readonly Weekday[]) => on.join() === some.join();
  if (is(WEEK)) return "Every day";
  if (is(WEEK.slice(0, 5))) return "Monday to Friday";
  const names = on.map((one) => `${one.charAt(0).toUpperCase()}${one.slice(1)}s`);
  const last = names.pop() ?? "";
  return names.length > 0 ? `${names.join(", ")} and ${last}` : last;
}

/**
 * When a routine last ran, on the clocks of its own zone, so that it reads like the time that was set. What came of it
 * is not known, so nothing is said of that.
 */
export function routineRan({ last_run_at: at, zone }: Routine, now: number): string {
  if (at === null) return "Has not run yet";
  const parts = (options: Intl.DateTimeFormatOptions, when: number) => {
    try {
      return new Intl.DateTimeFormat("en-GB", { ...options, timeZone: zone }).format(when);
    } catch {
      // A browser may not know a zone that the machine knows.
      return new Intl.DateTimeFormat("en-GB", options).format(when);
    }
  };
  const date = (when: number) => parts({ dateStyle: "medium" }, when);
  const day = date(at) === date(now) ? "today" : `on ${date(at)}`;
  return `Last run ${day} at ${parts({ timeStyle: "short" }, at)}`;
}

/** Why a routine that is switched on does not run for now, or `null`. `undefined` is a Foreman not known yet. */
export function routinePaused(
  { next_at, channel_archived }: Routine,
  foreman: Pick<Agent, "state"> | null | undefined,
): string | null {
  if (next_at === null) return null;
  if (channel_archived) return "Paused while its channel is archived";
  if (foreman === null) return "Paused while there is no Foreman";
  return foreman?.state === "stopped" ? "Paused while the Foreman is stopped" : null;
}

/** `1 ticket`, `14 tickets`. */
export const counted = (count: number, what: string) =>
  `${count.toLocaleString("en-GB")} ${what}${count === 1 ? "" : "s"}`;
