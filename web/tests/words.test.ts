import { expect, test } from "vitest";
import type {
  Agent,
  AgentState,
  Conversation,
  Person,
  Routine,
  TicketState,
  TryAgain,
} from "../src/wire";
import {
  agentLine,
  agentOffers,
  channelsIn,
  dayName,
  isStuck,
  offersFor,
  personName,
  readLabels,
  readNumbers,
  routineDays,
  routinePaused,
  routineRan,
  samePerson,
  seenHolder,
  terminalCommand,
  worksiteHead,
} from "../src/words";
import { people, routines } from "./wire/examples";

const HUMAN: Person = { kind: "human" };
const OPERATOR = people[3] as Person;

test("the command for a terminal survives a shell", () => {
  const foreman = people[2] as Extract<Person, { agent_id: unknown }>;
  const at = (worksite: string) => terminalCommand({ person: foreman, worksite });
  expect(at("/work/repo")).toBe("cd /work/repo && hopper open");
  expect(at("/work/it's $HOME")).toBe("cd '/work/it'\\''s $HOME' && hopper open");
  const operator = OPERATOR as Extract<Person, { agent_id: unknown }>;
  expect(terminalCommand({ person: operator, worksite: "/work" })).toBe("hopper open kestrel");
  if (operator.kind !== "operator") throw new Error("not an operator");
  const job = { ...operator.job, name: "-x" };
  expect(terminalCommand({ person: { ...operator, job }, worksite: "/work" })).toBe(
    "hopper open '-x'",
  );
});

test("general comes first in its category, whatever the other channels are called", () => {
  const held = {
    worksite: "/work/repo",
    unread: 0,
    unanswered: 0,
    read_through: 0,
  };
  const channel = (id: number, name: string): Conversation => ({
    ...held,
    id,
    kind: "channel",
    name,
    description: "",
    archived_at: null,
  });
  const direct: Conversation = { ...held, id: 4, kind: "direct", agent: OPERATOR };
  const shown = channelsIn([channel(1, "alpha"), direct, channel(2, "general"), channel(3, "web")]);
  expect(shown.map((one) => one.id)).toEqual([2, 1, 3]);
});

test("everybody has a name, and is only the same as themselves", () => {
  expect(people.map(personName)).toEqual(["You", "Hopper", "Foreman", "kestrel"]);
  for (const one of people) {
    expect(people.filter((other) => samePerson(one, other))).toEqual([one]);
  }
});

test("an agent says what it wants, and what can be done with it", () => {
  const agent = (state: AgentState): Agent => ({
    person: OPERATOR,
    worksite: "/a",
    conversation_id: 1,
    since: null,
    holds: [],
    copy: null,
    level: null,
    outdated: false,
    checking: null,
    ...state,
  });
  const blocked = agent({ state: "blocked", on: "permission", line: "Run make?" });
  expect(agentLine(blocked)).toBe("It asks for permission at its terminal. Run make?");
  const at = new Date(2030, 0, 2, 14, 5).getTime();
  const ended = (again: TryAgain | null) => agent({ state: "ended", why: "It fell over.", again });
  expect(agentLine(ended(null))).toBe("It fell over.");
  const next = "It fell over. Hopper starts it again by itself, next at 14:05.";
  expect(agentLine(ended({ tries: 0, at }))).toBe(next);
  expect(agentLine(ended({ tries: 1, at }))).toBe(`${next} It has tried 1 time so far.`);
});

test.each<[Agent["state"][], ReturnType<typeof agentOffers>]>([
  [
    ["starting", "idle", "working", "done", "blocked", "failed", "unknown"],
    ["stop", "restart", "close"],
  ],
  [
    ["ended", "stopped"],
    ["restart", "close"],
  ],
  [["closed"], []],
])("an agent that is %j can be told to %j", (states, offers) => {
  for (const state of states) expect(agentOffers({ state } as AgentState), state).toEqual(offers);
});

test("one that Hopper starts again by itself can be stopped", () => {
  const ended = { state: "ended", why: "", again: { tries: 1, at: 1 } } as const;
  expect(agentOffers(ended)).toEqual(["stop", "restart", "close"]);
});

test("an assignment names who held the ticket: an operator by its job, others by themselves", () => {
  expect(people.map(seenHolder)).toEqual([
    { kind: "human" },
    null,
    { kind: "foreman", agent_id: (people[2] as { agent_id: string }).agent_id },
    { kind: "operator", job_id: (OPERATOR as { job: { id: string } }).job.id },
  ]);
  expect(seenHolder(null)).toBeNull();
});

test.each<[TicketState, Person | null, string[]]>([
  ["new", null, ["promote", "close"]],
  ["ready", null, ["claim", "rerank", "close"]],
  ["claimed", HUMAN, ["finish", "block", "release", "close"]],
  ["blocked", HUMAN, ["finish", "claim", "release", "close"]],
  ["claimed", OPERATOR, ["close"]],
  ["blocked", OPERATOR, ["close"]],
  ["done", null, ["close", "return"]],
  ["closed", null, []],
])("what the person can do with a %s ticket", (state, holder, actions) => {
  expect(offersFor({ state, holder }).map((offer) => offer.action)).toEqual(actions);
});

test("only an agent that cannot go on by itself is stuck", () => {
  const states = ["starting", "idle", "working", "blocked", "done", "failed", "ended", "closed"];
  const stuck = states.filter((state) => isStuck({ state } as AgentState));
  expect(stuck).toEqual(["blocked", "failed"]);
});

test("days near today have a name", () => {
  const now = new Date(2030, 0, 2, 0, 30).getTime();
  expect(dayName(now - 29 * 60_000, now)).toBe("Today");
  expect(dayName(now - 31 * 60_000, now)).toBe("Yesterday");
  expect(dayName(new Date(2029, 11, 24, 9).getTime(), now)).toBe("Monday 24 December");
});

test("labels and ticket numbers are read as people type them", () => {
  expect(readLabels(" web, bug  idea,")).toEqual(["web", "bug", "idea"]);
  expect(readNumbers("#5, 7 12")).toEqual([5, 7, 12]);
  expect(readNumbers("")).toEqual([]);
  expect(() => readNumbers("5, five")).toThrow("Write tickets as their numbers");
});

test("a routine's days are said as a person would", () => {
  expect(routineDays(["friday"])).toBe("Fridays");
  expect(routineDays(["friday", "monday"])).toBe("Mondays and Fridays");
  expect(routineDays(["monday", "wednesday", "sunday"])).toBe("Mondays, Wednesdays and Sundays");
  const work = ["monday", "tuesday", "wednesday", "thursday", "friday"] as const;
  expect(routineDays(work)).toBe("Monday to Friday");
  expect(routineDays([...work, "saturday", "sunday"])).toBe("Every day");
});

const ROUTINE = routines.routines[0] as Routine;

test("the last run of a routine is told on the clocks of its own zone", () => {
  // 23:30 UTC is the next morning in Kolkata.
  const at = Date.UTC(2027, 0, 4, 23, 30);
  const ran = (now: number, last_run_at: number | null = at) =>
    routineRan({ ...ROUTINE, zone: "Asia/Kolkata", last_run_at }, now);
  expect(ran(at + 60_000)).toBe("Last run today at 05:00");
  expect(ran(at + 86_400_000)).toBe("Last run on 5 Jan 2027 at 05:00");
  expect(ran(at, null)).toBe("Has not run yet");
  expect(routineRan({ ...ROUTINE, zone: "Not/AZone" }, at)).toMatch(/^Last run on /);
});

test("a routine that does not run although it is on says why", () => {
  const on = { ...ROUTINE, next_at: 1, channel_archived: false };
  expect(routinePaused(on, { state: "idle" })).toBeNull();
  expect(routinePaused(on, { state: "ended" })).toBeNull();
  expect(routinePaused(on, undefined)).toBeNull();
  expect(routinePaused(on, null)).toBe("Paused while there is no Foreman");
  expect(routinePaused(on, { state: "stopped" })).toBe("Paused while the Foreman is stopped");
  const archived = { ...on, channel_archived: true };
  expect(routinePaused(archived, { state: "idle" })).toBe("Paused while its channel is archived");
  expect(routinePaused({ ...archived, next_at: null }, null)).toBeNull();
});

const FOREMAN: Person = { kind: "foreman", agent_id: "ag_f", floor_id: "fl_1" };
const job = (name: string): Person => ({
  kind: "operator",
  agent_id: `ag_${name}`,
  floor_id: "fl_1",
  job: { id: `jb_${name}`, name },
});
const as = (person: Person, status: AgentState): Agent =>
  ({
    person,
    worksite: "/work/repo",
    conversation_id: 1,
    since: null,
    holds: [],
    copy: null,
    level: null,
    checking: null,
    outdated: false,
    ...status,
  }) as Agent;
const BLOCKED = { state: "blocked", on: "question", line: "" } as AgentState;
const FAILED = { state: "failed", line: "" } as AgentState;

test.each<[string, Agent[], string, Agent["state"] | null, string | null]>([
  [
    "a Foreman alone, as it was",
    [as(FOREMAN, { state: "idle" })],
    "Foreman idle",
    "idle",
    "Foreman",
  ],
  [
    "Jobs at work while the Foreman idles",
    [
      as(FOREMAN, { state: "idle" }),
      as(job("kestrel"), { state: "working" }),
      as(job("heron"), { state: "working" }),
      as(job("ibis"), { state: "working" }),
    ],
    "Foreman idle, 3 Jobs working",
    "working",
    "Foreman",
  ],
  [
    "a Job that is starting counts as working",
    [as(FOREMAN, { state: "idle" }), as(job("kestrel"), { state: "starting", line: null })],
    "Foreman idle, 1 Job working",
    "working",
    "Foreman",
  ],
  [
    "a stuck Job comes before work, and is the target",
    [
      as(FOREMAN, { state: "idle" }),
      as(job("kestrel"), { state: "working" }),
      as(job("heron"), BLOCKED),
    ],
    "Foreman idle, heron blocked, 1 Job working",
    "blocked",
    "heron",
  ],
  [
    "two stuck Jobs give one word and lead to the Foreman",
    [as(FOREMAN, { state: "idle" }), as(job("kestrel"), BLOCKED), as(job("heron"), FAILED)],
    "Foreman idle, 2 Jobs blocked or failed",
    "failed",
    "Foreman",
  ],
  [
    "a stuck Foreman comes before Jobs at work",
    [as(FOREMAN, BLOCKED), as(job("kestrel"), { state: "working" })],
    "Foreman blocked, 1 Job working",
    "blocked",
    "Foreman",
  ],
  [
    "a closed Job is left out",
    [
      as(FOREMAN, { state: "idle" }),
      as(job("kestrel"), { state: "closed", note: "" }),
      as(job("heron"), { state: "working" }),
    ],
    "Foreman idle, 1 Job working",
    "working",
    "Foreman",
  ],
  [
    "a Job that ended is not working",
    [as(FOREMAN, { state: "idle" }), as(job("kestrel"), { state: "ended", why: "", again: null })],
    "Foreman idle",
    "idle",
    "Foreman",
  ],
  [
    "a stopped Foreman still shows as stopped when nobody works",
    [as(FOREMAN, { state: "stopped" })],
    "Foreman stopped",
    "stopped",
    "Foreman",
  ],
  [
    "a Foreman that is not running, with Jobs working",
    [
      as(FOREMAN, { state: "ended", why: "", again: null }),
      as(job("kestrel"), { state: "working" }),
    ],
    "Foreman not running, 1 Job working",
    "working",
    "Foreman",
  ],
  [
    "a Foreman that is not running",
    [as(FOREMAN, { state: "ended", why: "", again: null })],
    "Foreman not running",
    null,
    "Foreman",
  ],
  [
    "a closed Foreman is no Foreman",
    [as(FOREMAN, { state: "closed", note: "" })],
    "No Foreman",
    null,
    null,
  ],
  ["no agents at all", [], "No Foreman", null, null],
  [
    "Jobs working with no Foreman",
    [as(job("kestrel"), { state: "working" }), as(job("heron"), { state: "working" })],
    "No Foreman, 2 Jobs working",
    "working",
    null,
  ],
])("the head of a worksite says what its agents do: %s", (_name, agents, about, state, target) => {
  const head = worksiteHead(agents);
  expect(head.about).toBe(about);
  expect(head.state).toBe(state);
  expect(head.target ? personName(head.target.person) : null).toBe(target);
});
