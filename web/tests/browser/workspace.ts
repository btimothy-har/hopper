import type {
  ActOnTicket,
  ActOnWorksite,
  Agent,
  AgentId,
  AgentState,
  AssignResponse,
  AssignTicket,
  Attachment,
  AttachmentId,
  Blueprint,
  ChangeBody,
  ChangeFolder,
  ChannelSummary,
  CheckAccount,
  Conversation,
  EditChannel,
  EditRoutine,
  EditSettings,
  EditTicket,
  EngineState,
  Entry,
  Export,
  ExportWorksite,
  FileTicket,
  FolderLook,
  Import,
  JobLevel,
  LookAtFolder,
  OpenChannel,
  Person,
  Post,
  PostsResponse,
  Receipt,
  RenameWorksite,
  Routine,
  SettingsResponse,
  TakeIn,
  Ticket,
  TicketDetail,
  TicketRef,
  TicketState,
  TranscriptEntry,
  UpdateKind,
  Worksite,
  WritePost,
} from "../../src/wire";
import { Outbox } from "./outbox";
import { type Call, Refused } from "./stand-in";
import { Walkthroughs } from "./walkthroughs";

const HUMAN: Person = { kind: "human" };
export const OPERATOR: Person = {
  kind: "operator",
  agent_id: "ag_1",
  floor_id: "fl_1",
  job: { id: "jb_1", name: "kestrel" },
};

export const FOREMAN: Person = { kind: "foreman", agent_id: "ag_2", floor_id: "fl_1" };

interface StoredAgent {
  agent: Omit<Agent, "holds">;
  transcript: TranscriptEntry[];
  notes: Entry[];
  screen: string;
  /** What was asked of it, such as `stop` or the name of a key. */
  asked: string[];
  /** What may still run once it was stopped. */
  left?: string;
}

const idOf = (person: Person | null) =>
  person && "agent_id" in person ? person.agent_id : undefined;

interface StoredConversation {
  id: number;
  worksite: string;
  about:
    | { channel: string; description: string; archived_at: number | null }
    | { ticket: number }
    | { direct: Person };
  posts: Post[];
  read_through: number;
}

type StoredTicket = Ticket & { waits_for: number[] };

/** Worksites, tickets and conversations in memory, with just enough of the rules to try the app against. */
export class Workspace {
  readonly worksites: Worksite[] = [];
  private readonly inactive = new Set<string>();
  readonly tickets: StoredTicket[] = [];
  readonly conversations: StoredConversation[] = [];
  readonly agents: StoredAgent[] = [];
  readonly walkthroughs = new Walkthroughs(
    (worksite, number) => this.refOf(this.ticket(worksite, number)),
    ({ worksite, number, ticket }) =>
      this.tell({ type: "walkthrough_changed", number, ticket, worksite }),
    (worksite, ticket, text) => {
      this.post(this.ticket(worksite, ticket).conversation_id, text, { kind: "human" });
    },
  );
  readonly outbox = new Outbox(
    (worksite, number) => this.refOf(this.ticket(worksite, number)),
    ({ worksite, number, ticket }) =>
      this.tell({ type: "outbox_changed", number, ticket, worksite }),
    (one) => this.here(one),
  );
  routines: Omit<Routine, "channel_archived">[] = [];
  readonly blueprints: Blueprint[] = [];
  /** What was done in a run of a check, by its address below the blueprints. */
  readonly records = new Map<string, TranscriptEntry[]>();
  /** What the time of a run went on, by the same address. */
  readonly accounts = new Map<string, CheckAccount>();
  /** The first does what nobody set. */
  engines: EngineState[] = [{ name: "one", version: "1.2", problem: null, offers: null }];
  settings: SettingsResponse = {
    file: "/home/me/.config/hopper/settings.json",
    version: "1",
    problem: null,
    engines: { foreman: null, operator: null, checker: null },
    worksite_engines: {},
    models: {},
    worksite_models: {},
    copies: {},
    check_minutes: 60,
    leftover_days: 30,
    backups: 7,
    log_days: 7,
    port: 7430,
    hosts: [],
    setup: {},
    waits_for_restart: [],
    known_engines: [],
  };
  /** What was written with a key, by that key. */
  private readonly keys = new Map<string, unknown>();
  private readonly summaries = new Map<number, Omit<ChannelSummary, "posts_since">>();
  files = new Map<string, { about: Attachment; content: Buffer; used: boolean }>();
  private lastPost = 0;
  private lastConversation = 0;

  constructor(private readonly tell: (change: ChangeBody & { worksite: string }) => void) {}

  /** What the next file from another machine has in it, and what was asked for with it. */
  arrives: Import = {
    id: "2",
    name: "Shop",
    folder: "/old/shop",
    made_at: Date.UTC(2026, 11, 31, 12, 0),
    channels: 2,
    tickets: 14,
    posts: 2300,
    notes: 9,
    routines: 1,
    open_jobs: [],
    setup: null,
    had_copies_folder: false,
  };
  readonly takenIn: TakeIn[] = [];

  /** Its agents are stopped, as the server stops them. */
  makeInactive(key: string): void {
    this.inactive.add(key);
    for (const { agent } of this.agents) {
      const id = "agent_id" in agent.person ? agent.person.agent_id : null;
      if (id && agent.worksite === key && agent.state !== "closed") {
        this.setState(id, { state: "stopped" });
      }
    }
  }

  /** Folders with another repository, where the Foreman gets a new checkout. */
  readonly others = new Set<string>();
  /** Why a folder cannot be changed after the look at it, if so. */
  refusesChange: string | null = null;
  /** Worksites whose folder is not on the machine. */
  readonly gone = new Set<string>();

  private placeFor(from: string, folder: string): FolderLook {
    if (!folder.startsWith("/")) throw new Refused("invalid", "a worksite is a full path");
    const taken = this.worksites.find(({ key }) => key === folder);
    if (taken) {
      const why = `that folder is the worksite ${taken.label} already: choose another folder`;
      throw new Refused("conflict", why);
    }
    const runs = this.agents.filter(
      ({ agent }) => agent.worksite === from && !["stopped", "closed"].includes(agent.state),
    );
    const restarts = runs.map(({ agent }) => agent.person);
    const isOpen = restarts.some((person) => person.kind === "foreman");
    return { restarts, new_checkout: isOpen && this.others.has(folder) };
  }

  /** As after the person moved the repository and said so. */
  changeFolder(from: string, folder: string): Worksite {
    const worksite = this.worksites.find(({ key }) => key === from);
    if (!worksite) throw new Refused("not_found", "there is no such worksite");
    const all = [...this.tickets, ...this.conversations, ...this.routines];
    for (const one of [...all, ...this.agents.map(({ agent }) => agent)]) {
      if (one.worksite === from) one.worksite = folder;
    }
    // As the server does, what is set for the old folder goes along.
    const { worksite_engines, worksite_models, copies, setup } = this.settings;
    const byWorksite: Record<string, unknown>[] = [
      worksite_engines,
      worksite_models,
      copies,
      setup,
    ];
    for (const set of byWorksite) {
      if (set[from] === undefined) continue;
      set[folder] = set[from];
      delete set[from];
    }
    if (this.inactive.delete(from)) this.inactive.add(folder);
    worksite.key = folder;
    worksite.former = [...worksite.former, from].filter((one) => one !== folder);
    this.tell({ type: "worksite_changed", worksite: folder });
    return worksite;
  }

  /** Left out of the lists of all worksites, as by the server. */
  private here = (one: { worksite: string }) => !this.inactive.has(one.worksite);

  addWorksite(key: string, label = key.split("/").at(-1) ?? key): Worksite {
    const known = this.worksites.find((worksite) => worksite.key === key);
    if (known) return known;
    const worksite = { key, label, former: [] };
    this.worksites.push(worksite);
    this.converse(key, { channel: "general", description: "", archived_at: null });
    this.tell({ type: "worksite_added", worksite: key });
    return worksite;
  }

  addChannel(worksite: string, name: string, description = ""): number {
    return this.converse(worksite, { channel: name, description, archived_at: null }).id;
  }

  addRoutine(worksite: string, name: string, more: Partial<Routine> = {}): number {
    const id = this.routines.length + 1;
    this.routines.push({
      id,
      worksite,
      name,
      words: "Look at the board.",
      channel: "general",
      days: ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"],
      time: "08:00",
      zone: "Europe/Berlin",
      next_at: Date.now() + 3_600_000,
      last_run_at: null,
      ...more,
    });
    this.tell({ type: "routines_changed", worksite });
    return id;
  }

  private routine(id: number) {
    const found = this.routines.find((one) => one.id === id);
    if (!found) throw new Refused("not_found", "there is no such routine: it was taken away");
    return found;
  }

  private withChannel(routine: Omit<Routine, "channel_archived">): Routine {
    const channel_archived = this.conversations.some(
      ({ worksite, about }) =>
        worksite === routine.worksite &&
        "channel" in about &&
        about.channel === routine.channel &&
        about.archived_at !== null,
    );
    return { ...routine, channel_archived };
  }

  /** Writes a channel's summary anew, with all of its posts read. */
  summarise(channel: number, text: string, as_of = Date.now()): void {
    const { posts, worksite } = this.conversation(channel);
    this.summaries.set(channel, { text, through: posts.at(-1)?.id ?? 0, as_of });
    this.tell({ type: "summary_changed", conversation_id: channel, worksite });
  }

  private summaryOf(channel: number): ChannelSummary | null {
    const { posts, about } = this.conversation(channel);
    if (!("channel" in about)) throw new Refused("not_found", "there is no such channel");
    const kept = this.summaries.get(channel);
    if (!kept) return null;
    return { ...kept, posts_since: posts.filter((post) => post.id > kept.through).length };
  }

  /** Opens the direct line that every agent has from its start. */
  addAgent(worksite: string, agent: Person, level: JobLevel = "default"): number {
    const conversation_id = this.converse(worksite, { direct: agent }).id;
    const now = Date.now();
    const copy =
      agent.kind === "operator"
        ? { path: `/copies/${agent.job.name}`, branch: `job/${agent.job.name}` }
        : null;
    this.agents.push({
      agent: {
        person: agent,
        worksite,
        conversation_id,
        since: now,
        copy,
        outdated: false,
        level: agent.kind === "operator" ? level : null,
        checking: null,
        state: "idle",
      },
      transcript: [],
      notes: [],
      screen: "",
      asked: [],
    });
    this.tell({ type: "agent_changed", agent_id: idOf(agent) ?? "ag_0", worksite });
    return conversation_id;
  }

  agent(id: string | undefined): StoredAgent {
    const found = this.agents.find((one) => idOf(one.agent.person) === id);
    if (!found) throw new Refused("not_found", "there is no such agent");
    return found;
  }

  note(id: AgentId, text: string, more: Partial<Entry> = {}): Entry {
    const { notes, agent } = this.agent(id);
    const note: Entry = {
      id: notes.length + 1,
      floor_id: "fl_1",
      text,
      standing_rule: false,
      at: Date.now(),
      struck_at: null,
      struck_reason: null,
      ...more,
    };
    notes.push(note);
    this.tell({ type: "scratchpad_changed", entry: note.id, worksite: agent.worksite });
    return note;
  }

  setState(id: AgentId, state: AgentState): void {
    const { agent } = this.agent(id);
    Object.assign(agent, state, { since: Date.now() });
    this.tell({ type: "agent_changed", agent_id: id, worksite: agent.worksite });
  }

  private seen({ agent }: StoredAgent): Agent {
    const id = idOf(agent.person);
    const holds = this.tickets
      .filter((one) => idOf(one.holder) === id)
      .map(({ number, title, state, closed_as }) => ({ number, title, state, closed_as }));
    const checked = this.blueprints.find(
      (one) => one.stage === "checking" && idOf(one.operator) === id,
    );
    const open = checked?.steps.findIndex((step) => step.ended === null);
    return { ...agent, holds, checking: open === undefined ? null : open + 1 } as Agent;
  }

  /** Keeps a blueprint, in the place of the one with its number. */
  keepBlueprint(blueprint: Blueprint): void {
    const at = this.blueprints.findIndex((one) => one.id === blueprint.id);
    if (at < 0) this.blueprints.unshift(blueprint);
    else this.blueprints[at] = blueprint;
    const { id, worksite } = blueprint;
    this.tell({ type: "blueprint_changed", blueprint_id: id, worksite });
    const agent_id = idOf(blueprint.operator) ?? "ag_0";
    this.tell({ type: "agent_changed", agent_id, worksite });
  }

  private assign(worksite: string, number: number, request: AssignTicket): AssignResponse {
    const ticket = this.ticket(worksite, number);
    const { holder } = ticket;
    const seen = request.seen_holder;
    const known =
      holder === null ||
      (seen?.kind === holder.kind &&
        (seen.kind !== "operator" ||
          (holder.kind === "operator" && seen.job_id === holder.job.id)));
    if (known) {
      const job = this.agents
        .map((one) => one.agent.person)
        .flatMap((one) => (one.kind === "operator" ? [one.job] : []))
        .find((one) => one.id === request.job_id);
      if (!job) throw new Refused("not_found", "there is no such job");
      ticket.assigned_to = job;
      if (request.text) {
        this.enter(this.conversation(ticket.conversation_id), HUMAN, request.text, null);
      }
      this.tell({ type: "ticket_assigned", number, job_id: job.id, worksite });
    }
    return { assigned: known, ticket: this.view(ticket) };
  }

  private agentRoute(key: string, id: string, { query, body }: Call): unknown {
    switch (key) {
      case "GET agents":
        return {
          agents: this.agents
            .filter((one) => query.get("worksite") || this.here(one.agent))
            .filter((one) => query.get("closed") === "true" || one.agent.state !== "closed")
            .filter((one) => !query.get("worksite") || one.agent.worksite === query.get("worksite"))
            .map((one) => this.seen(one)),
        };
      case "POST foremen": {
        const { worksite } = body as { worksite: string };
        const agent_id: AgentId = `ag_${this.agents.length + 1}`;
        this.addAgent(worksite, { kind: "foreman", agent_id, floor_id: "fl_1" });
        this.setState(agent_id, { state: "starting", line: null });
        return this.seen(this.agent(agent_id));
      }
      case "GET agents/id":
        return this.seen(this.agent(id));
      case "POST agents/id/stop":
        this.agent(id).asked.push("stop");
        this.setState(id as AgentId, { state: "stopped" });
        if (this.agent(id).left) throw new Refused("unavailable", this.agent(id).left as string);
        return this.seen(this.agent(id));
      case "POST agents/id/restart":
        this.agent(id).asked.push("restart");
        this.agent(id).agent.outdated = false;
        this.setState(id as AgentId, { state: "starting", line: null });
        return this.seen(this.agent(id));
      case "POST agents/id/close":
        this.setState(id as AgentId, { state: "closed", note: "Everything was committed." });
        return this.seen(this.agent(id));
      case "GET agents/id/scratchpad":
        return { entries: this.agent(id).notes, more: 0 };
      case "GET agents/id/screen":
        return { text: this.agent(id).screen };
      case "POST agents/id/keys":
        this.agent(id).asked.push((body as { key: string }).key);
        return undefined;
      case "GET agents/id/transcript": {
        const from = Number(query.get("from") ?? 0);
        const entries = this.agent(id).transcript.slice(from, from + 100);
        return { entries, next: String(from + entries.length), fresh: false };
      }
      default:
        throw new Refused("not_found", "there is nothing at this address");
    }
  }

  /** The agent takes a post, and answers it when there is a text to answer with. */
  take(conversation: number, post: number, agent: Person, answer?: string): void {
    const found = this.conversation(conversation);
    const receipts = found.posts.find((one) => one.id === post)?.receipts ?? [];
    const index = receipts.findIndex((one) => idOf(one.agent) === idOf(agent));
    if (index < 0) throw new Error("that post is not for that agent");
    const at = Date.now();
    receipts[index] =
      answer === undefined
        ? { agent, progress: "taken", at }
        : { agent, progress: "answered", at, by: this.enter(found, agent, answer, null).id };
    this.tell({
      type: "receipt",
      conversation_id: conversation,
      post_id: post,
      worksite: found.worksite,
    });
  }

  file(request: FileTicket, author: Person = HUMAN): Ticket {
    const { worksite, title, body } = request;
    if (!title.trim() || !body.trim()) throw new Refused("invalid", "a ticket needs words");
    return this.once(request.key, () => {
      const number = this.tickets.filter((ticket) => ticket.worksite === worksite).length + 1;
      const conversation = this.converse(worksite, { ticket: number });
      const now = Date.now();
      const ticket: StoredTicket = {
        worksite,
        number,
        conversation_id: conversation.id,
        title,
        body,
        state: "new",
        rank: null,
        holder: null,
        held_since: null,
        assigned_to: null,
        done_by: null,
        closed_as: null,
        filed_by: author,
        parent: request.parent ?? null,
        children: { all: 0, closed: 0 },
        open_waits: [],
        waits_for: request.waits_for ?? [],
        labels: (request.labels ?? []).map((name) => ({ name, colour: "cyan" })),
        branch: null,
        pull: null,
        created_at: now,
        updated_at: now,
      };
      this.tickets.push(ticket);
      this.enter(conversation, author, "", "filed");
      this.tell({ type: "ticket_filed", number, worksite });
      return this.view(ticket);
    });
  }

  post(
    conversation: number,
    text: string,
    author: Person = HUMAN,
    key?: string | null,
    attachments: AttachmentId[] = [],
  ): Post {
    const found = this.conversation(conversation);
    if ("channel" in found.about && found.about.archived_at !== null) {
      throw new Refused("conflict", "this channel is archived: open it again first");
    }
    if ((!text.trim() && attachments.length === 0) || text.length > 8000) {
      throw new Refused("invalid", "a post needs a text of 1 to 8000 characters");
    }
    return this.once(key, () => {
      const files = attachments.map((id) => {
        const file = this.files.get(id);
        if (!file || file.used) throw new Refused("conflict", "a file is gone: choose it again");
        return file;
      });
      const post = this.enter(found, author, text, null, this.readers(found, author));
      for (const file of files) file.used = true;
      post.attachments = files.map((file) => file.about);
      return post;
    });
  }

  /** Keeps a file that a post may name later. What it is comes from its first bytes. */
  keep(name: string, content: Buffer): Attachment {
    const about: Attachment = {
      id: `at_${this.files.size + 1}`,
      name,
      type: content.subarray(1, 4).toString() === "PNG" ? "image/png" : "text/plain",
      size: content.length,
      removed_at: null,
    };
    this.files.set(about.id, { about, content, used: false });
    return about;
  }

  fileOf(id: string): { type: string; content: Buffer } {
    const file = this.files.get(id);
    if (!file) throw new Refused("not_found", "there is no such file");
    return { type: file.about.type, content: file.content };
  }

  act(worksite: string, number: number, request: ActOnTicket, author: Person = HUMAN): Ticket {
    const ticket = this.ticket(worksite, number);
    const text = request.text ?? "";
    const needsText = ["block", "finish", "release"].includes(request.action);
    if (needsText && !text) throw new Refused("invalid", "this update needs a text");
    const from: Record<ActOnTicket["action"], TicketState[]> = {
      promote: ["new"],
      rerank: ["ready"],
      claim: ["ready", "blocked"],
      block: ["claimed"],
      finish: ["claimed", "blocked"],
      release: ["claimed", "blocked"],
      return: ["done"],
      close: ["new", "ready", "claimed", "blocked", "done"],
    };
    if (!from[request.action].includes(ticket.state)) {
      throw new Refused("conflict", `ticket #${number} is ${ticket.state}`);
    }

    const queue = this.tickets
      .filter((one) => one.worksite === worksite && one.rank !== null && one !== ticket)
      .sort((a, b) => (a.rank ?? 0) - (b.rank ?? 0));
    const held = { holder: author, held_since: Date.now() };
    const free = { holder: null, held_since: null };
    const steps: Record<ActOnTicket["action"], [TicketState, UpdateKind, Partial<Ticket>]> = {
      promote: ["ready", "promote", {}],
      rerank: ["ready", "rerank", {}],
      claim: ["claimed", "claim", held],
      block: ["blocked", "block", {}],
      finish: ["done", "done", { ...free, done_by: author }],
      release: ["ready", "release", free],
      return: ["ready", "return", { done_by: null }],
      close: ["closed", "close", { ...free, done_by: null }],
    };
    const [state, kind, changed] = steps[request.action];
    Object.assign(ticket, changed, { state, rank: null, updated_at: Date.now() });
    if (request.action === "close") ticket.closed_as = request.reason;
    if (request.pull) ticket.pull = request.pull;
    if (state === "ready") {
      const rank = ("rank" in request ? request.rank : null) ?? 1;
      queue.splice(rank - 1, 0, ticket);
    }
    queue.forEach((one, index) => {
      one.rank = index + 1;
    });
    this.enter(this.conversation(ticket.conversation_id), author, text, kind);
    this.tell({ type: "ticket_moved", number, state, worksite });
    return this.view(ticket);
  }

  /** Somebody saves the file of settings, in an editor or here. */
  setSettings(change: Partial<SettingsResponse>): SettingsResponse {
    const version = `${Number(this.settings.version) + 1}`;
    this.settings = { ...this.settings, ...change, version };
    return this.settings;
  }

  /** The names come from the engines, whether those answer or not. */
  private shown(settings: SettingsResponse): SettingsResponse {
    return { ...settings, known_engines: this.engines.map(({ name }) => name) };
  }

  private editSettings({ version, ...change }: EditSettings): SettingsResponse {
    if (version !== this.settings.version) {
      throw new Refused("conflict", "the settings were changed meanwhile: look at them again");
    }
    return this.setSettings(change as Partial<SettingsResponse>);
  }

  /** What a file says is in it. Only one that begins as they do is one. */
  lookInto(file: string): Import {
    if (!file.startsWith("hopper-worksite 1")) {
      throw new Refused("invalid", "this is not a worksite that Hopper exported");
    }
    return this.arrives;
  }

  /** Answers a request, or `null` when it is about something else. */
  route(call: Call): { answer: unknown } | null {
    const { method, path, query, body } = call;
    const walked = this.walkthroughs.route(call) ?? this.outbox.route(call);
    if (walked) return walked;
    const of = /^\/api\/v1\/blueprints\/(\d+\/steps\/\d+\/checks\/\d+)\/record$/.exec(path);
    if (of?.[1]) {
      const all = this.records.get(of[1]);
      if (!all) throw new Refused("not_found", "There is no record of this check.");
      const from = Number(query.get("from") ?? 0);
      const answer = { entries: all.slice(from), next: String(all.length), fresh: from === 0 };
      return { answer };
    }
    const account = /^\/api\/v1\/blueprints\/(\d+\/steps\/\d+\/checks\/\d+)\/account$/.exec(path);
    if (account?.[1]) {
      const answer = this.accounts.get(account[1]);
      if (!answer) throw new Refused("not_found", "There is no record of this check.");
      return { answer };
    }
    if (path === "/api/v1/worksites/folder/look") {
      const { worksite, folder } = body as LookAtFolder;
      return { answer: this.placeFor(worksite, folder) };
    }
    const [, noun = "", id = "", verb = ""] =
      /^\/api\/v1\/([a-z]+)(?:\/(\d+|ag_\w+))?(?:\/([a-z]+))?$/.exec(path) ?? [];
    const worksite = query.get("worksite") ?? "";
    const number = Number(id);
    const answer = (value: unknown) => ({ answer: value });

    const key = `${method} ${noun}${id && "/id"}${verb && `/${verb}`}`;
    if (["agents", "foremen"].includes(noun)) {
      return answer(this.agentRoute(key, id, call));
    }
    switch (key) {
      case "GET settings":
        return answer(this.shown(this.settings));
      case "PATCH settings":
        return answer(this.shown(this.editSettings(body as EditSettings)));
      case "GET engines":
        return answer({ engines: this.engines });
      case "GET blueprints": {
        const agent = query.get("agent");
        const blueprints = this.blueprints.filter((one) => idOf(one.operator) === agent);
        return answer({ blueprints });
      }
      case "GET routines":
        return answer({
          routines: this.routines
            .filter((one) => one.worksite === worksite)
            .map((one) => this.withChannel(one)),
        });
      case "PATCH routines/id": {
        const routine = this.routine(number);
        routine.next_at = (body as EditRoutine).on ? Date.now() + 3_600_000 : null;
        this.tell({ type: "routines_changed", worksite: routine.worksite });
        return answer(this.withChannel(routine));
      }
      case "DELETE routines/id": {
        const gone = this.routine(number);
        this.routines = this.routines.filter((one) => one !== gone);
        this.tell({ type: "routines_changed", worksite: gone.worksite });
        return answer(undefined);
      }
      case "POST exports": {
        const { worksite } = body as ExportWorksite;
        const own = this.agents.filter(({ agent }) => agent.worksite === worksite);
        const open_jobs = own.flatMap(({ agent: { person } }) =>
          person.kind === "operator" ? [person.job.name] : [],
        );
        return answer({ id: "1", size: 12_345, open_jobs } satisfies Export);
      }
      case "POST imports/id": {
        const { folder, with_setup } = body as TakeIn;
        if (folder.includes("plain")) throw new Refused("invalid", "that is no git repository");
        this.takenIn.push({ folder, with_setup });
        const worksite = this.addWorksite(folder, this.arrives.name);
        this.file({ worksite: folder, title: "Came along", body: "From there." });
        return answer(worksite);
      }
      case "GET worksites":
        return answer({
          worksites: this.worksites.filter(({ key }) => !this.inactive.has(key)),
          inactive: this.worksites.filter(({ key }) => this.inactive.has(key)),
        });
      case "PATCH worksites": {
        const { worksite: key, label } = body as RenameWorksite;
        const found = this.worksites.find((one) => one.key === key);
        if (!found) throw new Refused("not_found", "there is no such worksite");
        found.label = label || (key.split("/").at(-1) ?? key);
        this.tell({ type: "worksite_changed", worksite: key });
        return answer(found);
      }
      case "GET worksites/folder":
        return answer({ is_there: !this.gone.has(worksite) });
      case "POST worksites/folder": {
        const { worksite: from, folder, label } = body as ChangeFolder;
        if (this.refusesChange) throw new Refused("conflict", this.refusesChange);
        this.placeFor(from, folder);
        const changed = this.changeFolder(from, folder);
        if (label !== null) changed.label = label || (folder.split("/").at(-1) ?? folder);
        return answer(changed);
      }
      case "POST worksites/act": {
        const { worksite: key, action } = body as ActOnWorksite;
        if (action === "make_active") this.inactive.delete(key);
        else this.makeInactive(key);
        this.tell({ type: "worksite_changed", worksite: key });
        return answer(undefined);
      }
      case "POST worksites": {
        const { key, label } = body as { key: string; label?: string };
        if (!key.startsWith("/")) throw new Refused("invalid", "a worksite is a full path");
        return answer(this.addWorksite(key, label ?? undefined));
      }
      case "GET tickets": {
        const states = query.get("state")?.split(",");
        const tickets = this.tickets.filter(
          (one) =>
            (worksite ? one.worksite === worksite : this.here(one)) &&
            (states ? states.includes(one.state) : one.state !== "closed"),
        );
        tickets.sort((a, b) => (a.rank ?? 0) - (b.rank ?? 0) || a.number - b.number);
        return answer({ tickets: tickets.map((one) => this.view(one)), more: false });
      }
      case "POST tickets":
        return answer(this.file(body as FileTicket));
      case "GET tickets/id":
        return answer(this.detail(worksite, number));
      case "PATCH tickets/id": {
        const { labels, ...rest } = body as EditTicket;
        const ticket = this.ticket(worksite, number);
        Object.assign(ticket, rest);
        if (labels) ticket.labels = labels.map((name) => ({ name, colour: "cyan" }));
        this.tell({ type: "ticket_edited", number, worksite });
        return answer(this.detail(worksite, number));
      }
      case "POST tickets/id/act":
        return answer(this.act(worksite, number, body as ActOnTicket));
      case "POST tickets/id/assign": {
        const wanted = body as AssignTicket;
        const key = wanted.text ? wanted.key : null;
        return answer(this.once(key, () => this.assign(worksite, number, wanted)));
      }
      case "GET conversations": {
        const archived = query.get("archived") === "true";
        const all = this.conversations.map((one) => this.about(one));
        return answer({
          conversations: all
            .filter(this.here)
            .filter((one) => one.kind !== "channel" || archived || one.archived_at === null)
            .filter((one) => one.kind !== "ticket" || one.state !== "closed" || one.unread > 0),
        });
      }
      case "POST channels": {
        const { worksite: where, name, description = "" } = body as OpenChannel;
        const made = this.converse(where, { channel: name, description, archived_at: null });
        this.tell({ type: "channel_changed", conversation_id: made.id, worksite: where });
        return answer(this.about(made));
      }
      case "GET channels/id/summary":
        return answer({ summary: this.summaryOf(number) });
      case "PATCH channels/id": {
        const found = this.conversation(number);
        if ("channel" in found.about) {
          const { about } = found;
          const { archived, name, description } = body as EditChannel;
          const taken = this.conversations.some(
            (one) =>
              one !== found &&
              one.worksite === found.worksite &&
              "channel" in one.about &&
              one.about.channel === name,
          );
          if (taken) {
            throw new Refused("conflict", "another channel has that name: choose another one");
          }
          if (name !== undefined) about.channel = name;
          if (description !== undefined) about.description = description;
          if (archived !== undefined) about.archived_at = archived ? Date.now() : null;
        }
        this.tell({ type: "channel_changed", conversation_id: number, worksite: found.worksite });
        return answer(this.about(found));
      }
      case "GET conversations/id/posts": {
        const found = this.conversation(number);
        const before = Number(query.get("before") ?? Number.MAX_SAFE_INTEGER);
        const all = found.posts.filter((post) => post.id < before);
        const posts = all.slice(-50);
        const page: PostsResponse = {
          conversation: this.about(found),
          posts,
          older: posts.length < all.length,
        };
        return answer(page);
      }
      case "POST conversations/id/posts": {
        const { text, key, attachments } = body as WritePost;
        return answer(this.post(number, text, HUMAN, key, attachments));
      }
      case "POST conversations/id/read": {
        const found = this.conversation(number);
        found.read_through = Math.max(found.read_through, (body as { through: number }).through);
        this.tell({ type: "read", conversation_id: number, worksite: found.worksite });
        return answer(undefined);
      }
      default:
        return null;
    }
  }

  private once<T>(key: string | null | undefined, write: () => T): T {
    if (!key) return write();
    if (!this.keys.has(key)) this.keys.set(key, write());
    return this.keys.get(key) as T;
  }

  private converse(worksite: string, about: StoredConversation["about"]): StoredConversation {
    this.lastConversation += 1;
    const made = { id: this.lastConversation, worksite, about, posts: [], read_through: 0 };
    this.conversations.push(made);
    return made;
  }

  /** Who a post is for: the ticket's holder, a channel's Foreman or the agent of a direct line. */
  private readers({ worksite, about }: StoredConversation, author: Person): Person[] {
    const reader =
      "direct" in about
        ? about.direct
        : "ticket" in about
          ? this.ticket(worksite, about.ticket).holder
          : author.kind === "human" &&
            this.agents
              .filter((one) => one.agent.worksite === worksite)
              .map((one) => one.agent.person)
              .find((one) => one.kind === "foreman");
    return reader && idOf(reader) && idOf(reader) !== idOf(author) ? [reader] : [];
  }

  private enter(
    conversation: StoredConversation,
    author: Person,
    text: string,
    change: UpdateKind | null,
    readers: Person[] = [],
  ): Post {
    this.lastPost += 1;
    const receipts = readers.map((agent): Receipt => ({ agent, progress: "posted" }));
    const post: Post = {
      id: this.lastPost,
      number: this.lastPost,
      author,
      at: Date.now(),
      text,
      change,
      receipts,
      attachments: [],
    };
    conversation.posts.push(post);
    const { id, worksite, about } = conversation;
    this.tell({
      type: "posted",
      conversation_id: id,
      post_id: post.id,
      worksite,
      ...("ticket" in about && { ticket: about.ticket }),
    });
    return post;
  }

  private ticket(worksite: string, number: number): StoredTicket {
    const found = this.tickets.find((one) => one.worksite === worksite && one.number === number);
    if (!found) throw new Refused("not_found", `there is no ticket #${number}`);
    return found;
  }

  private conversation(id: number): StoredConversation {
    const found = this.conversations.find((one) => one.id === id);
    if (!found) throw new Refused("not_found", "there is no such conversation");
    return found;
  }

  private view({ waits_for: waits, ...ticket }: StoredTicket): Ticket {
    const under = this.tickets.filter(
      (one) => one.worksite === ticket.worksite && one.parent === ticket.number,
    );
    return {
      ...ticket,
      children: { all: under.length, closed: under.filter((one) => one.closed_as).length },
      open_waits: waits.filter((number) => this.ticket(ticket.worksite, number).state !== "closed"),
    };
  }

  private refOf({ number, title, state, closed_as }: StoredTicket): TicketRef {
    return { number, title, state, closed_as };
  }

  private detail(worksite: string, number: number): TicketDetail {
    const ticket = this.ticket(worksite, number);
    return {
      ...this.view(ticket),
      parent_ticket:
        ticket.parent === null ? null : this.refOf(this.ticket(worksite, ticket.parent)),
      child_tickets: this.tickets
        .filter((one) => one.worksite === worksite && one.parent === number)
        .map((one) => this.refOf(one)),
      waits_for: ticket.waits_for.map((waited) => this.refOf(this.ticket(worksite, waited))),
      links: ticket.pull
        ? [{ kind: "pull", value: ticket.pull, author: HUMAN, at: ticket.updated_at }]
        : [],
    };
  }

  private about({ id, worksite, about, posts, read_through }: StoredConversation): Conversation {
    const shared = {
      id,
      worksite,
      read_through,
      // As the store counts it: a change of state is not unread, and neither is the person's own word.
      unread: posts.filter(
        (post) => post.id > read_through && post.author.kind !== "human" && post.change === null,
      ).length,
      unanswered: 0,
    };
    if ("channel" in about) {
      const { channel: name, description, archived_at } = about;
      return { ...shared, kind: "channel", name, description, archived_at };
    }
    if ("direct" in about) return { ...shared, kind: "direct", agent: about.direct };
    const { number, title, state, parent } = this.ticket(worksite, about.ticket);
    return { ...shared, kind: "ticket", number, title, state, parent };
  }
}
