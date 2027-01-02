// The shapes that cross the wire, as `crates/protocol` defines them. `references/api.md` says which route takes and answers
// with which. Written by hand: `tests/wire/examples.ts` holds what the Rust side really sends, and the type check
// compares the two.

/** Milliseconds since the epoch. */
export type Millis = number;
/** A normalised absolute path. */
export type WorksiteKey = string;
/** Counts from 1 in each worksite. */
export type TicketNumber = number;
export type FloorId = `fl_${string}`;
export type JobId = `jb_${string}`;
export type AgentId = `ag_${string}`;
export type AttachmentId = `at_${string}`;

// Errors

export type ErrorKind =
  | "invalid"
  | "unauthorized"
  | "forbidden"
  | "not_found"
  | "conflict"
  /** Something that Hopper needs on its machine does not answer. The message says what to do. */
  | "unavailable"
  | "internal";

export interface ErrorResponse {
  error: ErrorKind;
  /** Written for whoever asked, and says what to do next. */
  message: string;
}

// People and sign-in

export interface JobRef {
  id: JobId;
  name: string;
}

export type Person =
  | { kind: "human" }
  /** Hopper itself. */
  | { kind: "program" }
  | { kind: "foreman"; agent_id: AgentId; floor_id: FloorId }
  | { kind: "operator"; agent_id: AgentId; floor_id: FloorId; job: JobRef };

export interface Me {
  person: Person;
}

export interface LinkResponse {
  /** Starts with `/`. Put the address you reach the server at in front. */
  path: string;
}

export interface CodeResponse {
  /** Six digits. */
  code: string;
}

export interface SignIn {
  /** As it was typed. Spaces and hyphens do not count. */
  code: string;
}

export interface SignInByLink {
  /** What the link has as `t`. */
  token: string;
}

// Settings

/** Which engine does what, by name. Whatever is null is decided elsewhere. */
export interface EngineChoice {
  foreman: string | null;
  operator: string | null;
  checker: string | null;
}

/** A model and how hard it thinks, in an engine's own words. Whatever is null is decided elsewhere. */
export interface ModelChoice {
  model: string | null;
  effort: string | null;
}

/** What one engine works with in each role. What is null the engine decides, but the summary of a channel takes what
 * `foreman` says, and a high or low job what `job_default` says. */
export interface ModelsChoice {
  foreman: ModelChoice;
  job_high: ModelChoice;
  job_default: ModelChoice;
  job_low: ModelChoice;
  checker: ModelChoice;
  /** Whoever keeps the summaries of channels. */
  summary: ModelChoice;
  subagents: ModelChoice;
}

export interface CopiesChoice {
  /** The folder they are made in. Without it they are with Hopper's own files. */
  folder: string | null;
  /** The only folders of the repository that a copy has, besides the worksite's own. */
  only: string[] | null;
}

/** What a browser may change. */
export interface OpenSettings {
  engines: EngineChoice;
  worksite_engines: Record<WorksiteKey, EngineChoice>;
  /** By the name of the engine. */
  models: Record<string, ModelsChoice>;
  worksite_models: Record<WorksiteKey, Record<string, ModelsChoice>>;
  copies: Record<WorksiteKey, CopiesChoice>;
  /** What runs in every new working copy of a worksite. */
  setup: Record<WorksiteKey, string>;
  check_minutes: number;
  leftover_days: number;
  backups: number;
  log_days: number;
  /** The names besides this machine's own that the server answers to. */
  hosts: string[];
}

export interface SettingsResponse extends OpenSettings {
  /** Where the file is on the machine that Hopper runs on. */
  file: string;
  version: string;
  /** Why the file cannot be read. The values are then the last ones that could be, and nothing can be changed. */
  problem: string | null;
  port: number;
  /** What the file says and the running server does not do yet. */
  waits_for_restart: string[];
  /** The names of the engines here, which need not be asked for that. The first is the default. */
  known_engines: string[];
}

/** What is left out or null stays as it is. A map replaces the one that was there. */
export type EditSettings = { version: string } & {
  [Name in keyof OpenSettings]?: OpenSettings[Name] | null;
};

export interface EngineState {
  name: string;
  version: string | null;
  /** Why it cannot work now, in words for the person who has to fix it. */
  problem: string | null;
  /** What can be set about its models. Null when nobody can say. */
  offers: ModelsOffered | null;
}

export interface ModelsOffered {
  /** What this person can choose from, in the engine's order. */
  models: OfferedModel[];
  /** Why the engine did not say which models there are. */
  models_problem: string | null;
  /** Its words for how hard a model thinks, the least first. */
  efforts: string[];
  /** Whether subagents can have a model of their own. */
  subagent_model: boolean;
  subagent_effort: boolean;
}

export interface OfferedModel {
  /** What the settings say to choose it. */
  name: string;
  /** What a person calls it. */
  label: string;
  /** Who provides it, where the engine has several. */
  group: string | null;
  /** The engine's words that this model takes. Empty when it cannot be told how hard to think. */
  efforts: string[];
}

export interface EnginesResponse {
  /** The first is the default. */
  engines: EngineState[];
}

// Worksites

export interface Worksite {
  key: WorksiteKey;
  label: string;
  /** The folders it was in before, by which old addresses still name it. */
  former: WorksiteKey[];
}

export interface RenameWorksite {
  worksite: WorksiteKey;
  label: string;
}

export interface LookAtFolder {
  worksite: WorksiteKey;
  folder: WorksiteKey;
}

export interface FolderLook {
  /** The agents that run, which are restarted once. */
  restarts: Person[];
  /** The Foreman is open and gets a new checkout, since its own belongs to another repository. */
  new_checkout: boolean;
}

export interface ChangeFolder {
  worksite: WorksiteKey;
  folder: WorksiteKey;
  /** Another name along with it. A blank one is the new folder's own, and `null` leaves the name. */
  label: string | null;
}

/** Whether a worksite's folder is on the machine now. */
export interface FolderResponse {
  is_there: boolean;
}

export interface WorksitesResponse {
  /** The active ones. */
  worksites: Worksite[];
  inactive: Worksite[];
}

export interface ActOnWorksite {
  worksite: WorksiteKey;
  action: "make_inactive" | "make_active";
}

export interface AddWorksite {
  key: WorksiteKey;
  /** The folder's own name when left out. */
  label?: string | null;
}

export interface ExportWorksite {
  worksite: WorksiteKey;
}

/** A worksite's file, ready to be fetched for an hour. */
export interface Export {
  id: string;
  /** In bytes. */
  size: number;
  /** The Jobs that are open. They do not come along, and what they did not push stays behind. */
  open_jobs: string[];
}

/** What is in a worksite's file that was sent. Nothing of it is taken in yet. */
export interface Import {
  id: string;
  name: string;
  /** Where the worksite was on the other machine. */
  folder: string;
  made_at: number;
  channels: number;
  tickets: number;
  posts: number;
  notes: number;
  routines: number;
  /** The Jobs that were open when the file was made. */
  open_jobs: string[];
  /** The command that ran in every new working copy there. It runs here only when `TakeIn` says so. */
  setup: string | null;
  /** Whether the other machine had a folder of its own for working copies. That one stays there. */
  had_copies_folder: boolean;
}

export interface TakeIn {
  /** The clone of its repository on this machine. */
  folder: WorksiteKey;
  with_setup?: boolean;
}

// Tickets

export type TicketState = "new" | "ready" | "claimed" | "blocked" | "done" | "closed";
export type CloseReason = "merged" | "completed" | "dropped";
export type LabelColour = "red" | "green" | "yellow" | "blue" | "magenta" | "cyan";
export type LinkKind = "branch" | "pull";

/** What an entry in a ticket's conversation did to the ticket. */
export type UpdateKind =
  | "filed"
  | "promote"
  | "rerank"
  | "claim"
  | "takeover"
  | "block"
  | "done"
  | "release"
  | "release_session_end"
  | "return"
  | "close";

export interface ChildCount {
  all: number;
  closed: number;
}

export interface TicketLabel {
  name: string;
  colour: LabelColour;
}

export interface Ticket {
  worksite: WorksiteKey;
  number: TicketNumber;
  /** Where it is talked about, and where its changes are recorded. */
  conversation_id: number;
  title: string;
  body: string;
  state: TicketState;
  /** Its place in the queue, from 1. Only a ready ticket has one. */
  rank: number | null;
  holder: Person | null;
  held_since: Millis | null;
  assigned_to: JobRef | null;
  /** Who last reported it done, while it is done. */
  done_by: Person | null;
  closed_as: CloseReason | null;
  filed_by: Person;
  parent: TicketNumber | null;
  children: ChildCount;
  /** The tickets it waits for that are not closed. */
  open_waits: TicketNumber[];
  labels: TicketLabel[];
  /** The newest branch and pull request recorded on it. */
  branch: string | null;
  pull: string | null;
  created_at: Millis;
  updated_at: Millis;
}

export interface TicketRef {
  number: TicketNumber;
  title: string;
  state: TicketState;
  closed_as: CloseReason | null;
}

export interface Link {
  kind: LinkKind;
  value: string;
  author: Person;
  at: Millis;
}

/** A ticket with everything around it. What was said and done on it is in its conversation. */
export interface TicketDetail extends Ticket {
  parent_ticket: TicketRef | null;
  child_tickets: TicketRef[];
  waits_for: TicketRef[];
  /** Oldest first. */
  links: Link[];
}

export interface TicketsResponse {
  tickets: Ticket[];
  /** The limit cut the list short. */
  more: boolean;
}

export interface FileTicket {
  worksite: WorksiteKey;
  title: string;
  body: string;
  parent?: TicketNumber | null;
  waits_for?: TicketNumber[];
  labels?: string[];
  /** Chosen by the sender. Filing again with the same key answers with the ticket filed the first time. */
  key?: string | null;
}

/** What to do, named. A request never says what state the sender believes the ticket is in. */
export type TicketAction =
  | { action: "promote"; rank?: number | null }
  | { action: "rerank"; rank: number }
  | { action: "claim" }
  | { action: "block" }
  | { action: "finish" }
  | { action: "release"; rank?: number | null }
  | { action: "return"; rank?: number | null }
  | { action: "close"; reason: CloseReason };

export type ActOnTicket = TicketAction & {
  /** `block`, `finish` and `release` need one. */
  text?: string;
  branch?: string | null;
  pull?: string | null;
};

/** A field that is left out stays as it is. `waits_for` and `labels` are the whole new set. */
export interface EditTicket {
  title?: string;
  body?: string;
  /** `null` takes the ticket out from under its parent. */
  parent?: TicketNumber | null;
  waits_for?: TicketNumber[];
  labels?: string[];
}

export type SeenHolder =
  | { kind: "human" }
  | { kind: "foreman"; agent_id: AgentId }
  | { kind: "operator"; job_id: JobId };

export type BlueprintChoice = "needed" | "not_needed";

export interface AssignTicket {
  job_id: JobId;
  /**
   * Where to start. It goes into the first message that Hopper writes for a new ticket. A job that had the ticket before
   * gets it alone.
   */
  text?: string | null;
  /** Standing rules of the worksite, by their number in the scratchpad. The job gets their words with a new ticket. */
  rules?: number[];
  /** What holds for this job only, told like the rules. */
  limits?: string[];
  /** Whether the job has to file a blueprint before it changes code. Without one that is needed it cannot finish. */
  blueprint?: BlueprintChoice | null;
  /** Who held the ticket when the sender last read it. Needed when someone else does. */
  seen_holder?: SeenHolder | null;
  /** As in `FileTicket`. */
  key?: string | null;
}

export interface AssignResponse {
  /** `false` when somebody other than `seen_holder` holds the ticket. Nothing was changed. */
  assigned: boolean;
  ticket: Ticket;
}

export interface LabelsResponse {
  labels: TicketLabel[];
}

// Conversations

export type ConversationKind =
  | {
      kind: "channel";
      name: string;
      /** One line about what belongs here. Empty where nobody has said. */
      description: string;
      archived_at: Millis | null;
    }
  | {
      kind: "ticket";
      number: TicketNumber;
      title: string;
      state: TicketState;
      /** The ticket it is under, if any. */
      parent: TicketNumber | null;
    }
  /** The person and one agent. */
  | { kind: "direct"; agent: Person };

export type Conversation = ConversationKind & {
  id: number;
  worksite: WorksiteKey;
  /** Posts by others that the person has not read. A change of state on a ticket is not one of them. */
  unread: number;
  /** Posts by the person that no agent has answered. In a channel also those that no Foreman has had yet. */
  unanswered: number;
  /** The newest post the person has read, or 0. */
  read_through: number;
};

export interface ConversationsResponse {
  conversations: Conversation[];
}

/** One entry in a conversation. A ticket's changes stand between the posts, in the order they happened. */
export interface Post {
  id: number;
  /** What agents know it by and quote. It counts by worksite, and the app shows it nowhere. */
  number: number;
  author: Person;
  at: Millis;
  /** May be empty when it records a change that needed no words. */
  text: string;
  /** What this entry did to the ticket, or `null` when somebody was only talking. */
  change: UpdateKind | null;
  /** The agents it is for, and how far it got with each. */
  receipts: Receipt[];
  /** The files that came with it, in the order they were given. */
  attachments: Attachment[];
  /** The comments on a walkthrough that it brought. Its text only says their numbers. */
  comments?: SentComments;
  /** The same for the person's comments on a text in the outbox. */
  text_comments?: SentTextComments;
}

/** A file. It is sent before its post, and belongs to one post for good. */
export interface Attachment {
  id: AttachmentId;
  /** One line, to show and to save it under. It is no path. */
  name: string;
  type: AttachmentType;
  /** In bytes. */
  size: number;
  /** When the file itself was cleared away. Its name stays. */
  removed_at: Millis | null;
}

/** What a file is, by its content alone. Text is any in UTF-8, so also a web page, a script or an SVG. */
export type AttachmentType =
  | "image/png"
  | "image/jpeg"
  | "image/gif"
  | "image/webp"
  | "application/pdf"
  | "text/plain"
  | "application/octet-stream";

export type Receipt = { agent: Person } & (
  | { progress: "posted" }
  /** It entered a turn of the agent. */
  | { progress: "taken"; at: Millis }
  /** The agent answered with the post that has the number `by`. */
  | { progress: "answered"; at: Millis; by: number }
);

export interface PostsResponse {
  conversation: Conversation;
  /** Oldest first. */
  posts: Post[];
  /** There are posts before the first one here. Ask again with `before` set to its id. */
  older: boolean;
}

/** What the person sees on top of a channel when they come back to it. */
export interface ChannelSummary {
  /** One or two paragraphs of plain prose with an empty line between them, at most 600 characters in all. */
  text: string;
  /** The newest post that was read for it. */
  through: number;
  /** When the posts were read for it. No post until then came after `through`. */
  as_of: Millis;
  /** How many posts there are after `through`, whoever wrote them. */
  posts_since: number;
}

export interface ChannelSummaryResponse {
  /** `null` while the channel has none. */
  summary: ChannelSummary | null;
}

export type Weekday =
  | "monday"
  | "tuesday"
  | "wednesday"
  | "thursday"
  | "friday"
  | "saturday"
  | "sunday";

/** What the person wants the worksite's Foreman to look at, and when. */
export interface Routine {
  id: number;
  worksite: WorksiteKey;
  name: string;
  words: string;
  /** The name of the channel that the Foreman posts in when there is something to say. */
  channel: string;
  /** The routine rests while its channel is archived. */
  channel_archived: boolean;
  /** From Monday on, and never empty. */
  days: Weekday[];
  /** What the clocks of `zone` show when it is due, such as `08:00`. */
  time: string;
  zone: string;
  /** When it is due next. `null` while it is switched off. */
  next_at: Millis | null;
  /** When it was last handed to a Foreman. What came of that is not known. */
  last_run_at: Millis | null;
}

export interface RoutinesResponse {
  routines: Routine[];
}

export interface EditRoutine {
  /** Whether it is switched on. Switching it on again counts from now. */
  on: boolean;
}

export interface OpenChannel {
  worksite: WorksiteKey;
  name: string;
  description?: string;
}

/** What is absent stays as it is. */
export interface EditChannel {
  archived?: boolean;
  name?: string;
  /** An empty one takes the description away. */
  description?: string;
}

export interface WritePost {
  /** May be empty when a file comes with it. */
  text: string;
  /** Chosen by the sender. Posting again with the same key answers with the first post and writes nothing. */
  key?: string | null;
  /** Agents that shall hear of it besides those who do anyway. */
  mentions?: AgentId[];
  /** Files that were sent before and are in no post yet. */
  attachments?: AttachmentId[];
}

export interface MarkRead {
  through: number;
}

// Agents

export type WaitsFor = "permission" | "question" | "sign_in" | "unsaid";

/** Hopper's next try to start a Foreman whose program ended. */
export interface TryAgain {
  /** How many tries there were since it last stayed up. */
  tries: number;
  /** When the next one is due. */
  at: Millis;
}

/** `done` is the end of a turn and not of the work, and no state says that a post was read. */
export type AgentState =
  /** Its working copy is being made, or its engine has not called yet. `line` says what the start waits for, when
   * that is something that may take long. */
  | { state: "starting"; line: string | null }
  | { state: "idle" }
  | { state: "working" }
  | { state: "done" }
  /** It waits for a person at its terminal. `line` is the engine's own text for what it wants. */
  | { state: "blocked"; on: WaitsFor; line: string }
  /** Its last turn failed, for example because a sign-in ran out. Or the terminals are gone and cannot be started. */
  | { state: "failed"; line: string }
  /** Nobody can tell right now. */
  | { state: "unknown" }
  /** It does not run. Restarting it goes on with the same conversation. With `again`, Hopper does that by itself. */
  | { state: "ended"; why: string; again: TryAgain | null }
  /** The person stopped it. Restarting it goes on with the same conversation, and nothing else starts it. */
  | { state: "stopped" }
  /** It cannot be restarted. `note` says what became of its working copy. */
  | { state: "closed"; note: string | null };

export type Agent = AgentState & {
  person: Person;
  worksite: WorksiteKey;
  /** Its direct line. */
  conversation_id: number;
  /** When it got into this state, if that is known. */
  since: Millis | null;
  /** The tickets it holds. One that is idle or done and still has some stopped with open work. */
  holds: TicketRef[];
  /** An operator's own checkout, once there is one. */
  copy: { path: string; branch: string } | null;
  /** How strong a model its job asked for. Only a job has one. */
  level: JobLevel | null;
  /** The step of its blueprint that is being checked, counted from 1. It is `working` while it waits for that. */
  checking: number | null;
  /** It runs, and a restart would start it with other files, tools or flags than it has. */
  outdated: boolean;
};

export interface AgentsResponse {
  agents: Agent[];
}

export interface StartForeman {
  worksite: WorksiteKey;
}

export type JobLevel = "high" | "default" | "low";

export interface OpenJob {
  worksite: WorksiteKey;
  /** No other open job in the worksite has it. */
  name: string;
  /** Null is the default one. */
  level: JobLevel | null;
}

/** An agent, and how a program on the server's own machine finds its terminal. */
export interface AgentTerminal {
  agent: Agent;
  /** The run it is in. A restart gives it another one. */
  session: string | null;
  socket: string;
}

export interface Screen {
  /** Plain text, one line for each row. */
  text: string;
}

export type TerminalKey = "enter" | "escape" | "up" | "down" | "left" | "right";

export interface PressKey {
  key: TerminalKey;
}

/** What an agent saw, said and did, whatever its engine. */
export type TranscriptEntry = { at: Millis | null } & (
  /** What the agent was told, by a post or at its terminal. */
  | { kind: "told"; text: string }
  | { kind: "said"; text: string }
  | { kind: "thought"; text: string }
  /** The `returned` with the same `call` has the answer, and may come much later. */
  | { kind: "called"; call: string; tool: string; arguments: unknown }
  | { kind: "returned"; call: string; text: string; failed: boolean }
  /** The conversation was shortened, and this stands for what came before. */
  | { kind: "shortened"; summary: string }
  /** The engine reported a failure. */
  | { kind: "failed"; text: string }
);

/** What the time of one run of a check went on, by the record of what its Checker did. */
export interface CheckAccount {
  /** How many calls there were. */
  calls: number;
  /** Those that were answered, the longest time first, and ten at most. */
  longest: {
    tool: string;
    /** Its command, or the first text that it was given. */
    about: string;
    /** `about` is a command. Without that, only the tool says what kind of call it was. */
    is_command: boolean;
    calls: number;
    /** `null` when the engine did not say when any of them ran. */
    ms: number | null;
    /** A call of another row ran in some of that time. */
    beside_others: boolean;
  }[];
  /** The time of each tool, the longest first. */
  tools: { tool: string; calls: number; ms: number | null }[];
  /** Those that the record has no answer to. That does not say which one was cut off. */
  unanswered: { tool: string; about: string; is_command: boolean; before_end_ms: number | null }[];
  /** Some calls ran at the same time, so the times can add up to more than the check took. */
  overlaps: boolean;
}

export interface TranscriptResponse {
  /** Oldest first. */
  entries: TranscriptEntry[];
  /** Send as `from` for what comes after. Opaque. */
  next: string;
  /** These entries replace all that came before, because the agent has another conversation now. */
  fresh: boolean;
}

// Blueprints

/** `research` is the only kind that nothing checks. */
export type StepKind = "research" | "design" | "spec" | "build";
/** Who answered a hold. */
export type Judge = "person" | "foreman";

/** A Job's blueprint. A Job has one at a time that is not over. */
export type Blueprint = BlueprintStage & {
  id: number;
  worksite: WorksiteKey;
  /** Whose blueprint it is. */
  operator: Person;
  goals: string[];
  tickets: TicketNumber[];
  /** In order. The open one is the first whose `ended` is `null`. */
  steps: Step[];
  /** How many checks and holds there were. */
  count: number;
  created_at: Millis;
  /** When anything about it changed last. */
  updated_at: Millis;
};

export type BlueprintStage =
  /** The Operator works on the open step, or answers what its Checker found. */
  | { stage: "working" }
  | { stage: "checking"; check: number }
  /** Send `hold` back with the answer. */
  | { stage: "held"; hold: number; because: HoldReason }
  | { stage: "finished" }
  | { stage: "stopped"; why: string };

/** What each can be answered with is in `references/api.md`. */
export type HoldReason =
  /** The Operator declined something that the Checker says must be fixed. */
  | { kind: "declined" }
  /** The Checker still found something wrong after three looks or more. */
  | { kind: "not_settled" }
  /** There is no result. `why` is for the person. */
  | { kind: "check_failed"; why: string }
  /** The Checker found nothing wrong, and could not check these. `missing` is what it would have needed. */
  | { kind: "not_checked"; what: { criterion: string; missing: string }[] }
  /** The Operator wants to change what it is measured by. */
  | { kind: "change_asked"; change: BlueprintChange };

/** What is `null` stays as it is. */
export interface BlueprintChange {
  reason: string;
  goals: string[] | null;
  /** The whole new list for the open step. */
  criteria: string[] | null;
  /** All steps after the open one. */
  later_steps: NewStep[] | null;
}

export interface NewStep {
  kind: StepKind;
  goal: string;
  criteria: string[];
}

export interface Step extends NewStep {
  /** The Operator's own account of what it did. */
  result: string | null;
  /** How often a Checker has looked at it and said something. */
  looks: number;
  /** Something was done that no Checker has seen. */
  look_due: boolean;
  /** What the last look that was taken found out. Absent before the first one. */
  seen?: LastLook;
  items: BlueprintItem[];
  /** Every run of a check of it, the oldest first. One that failed is among them, and one that was cut off. */
  checks: Check[];
  ended: StepEnded | null;
}

export interface LastLook {
  /** The files it was about, as a git tree. */
  tree: string;
  /** It covered the whole change, and so the goals. */
  whole: boolean;
  criteria: Held[];
  goals: Held[];
}

/** A criterion or goal that a look found to hold, in its own words, and which look that was. */
export interface Held {
  words: string;
  look: number;
}

/** One run of a check. A check that a restarted server runs again has a run for each time, with the same number. */
export interface Check {
  number: number;
  /** One entry for each model that worked on it. None when the engine did not say. */
  used: Used[];
  /** Null for a check from before times were kept. */
  started_at: Millis | null;
  /** Null while it runs, and for a run that was cut off. */
  ended_at: Millis | null;
  /** How long it was allowed to take, in milliseconds. */
  limit_ms: number | null;
}

/** The tokens that one model read and wrote. */
export interface Used {
  /** As the engine names it. */
  model: string;
  /** What it read for the first time. */
  input: number;
  output: number;
  /** What it read again from the provider's cache. */
  cache_read: number;
  /** What it read and the provider put into its cache. */
  cache_write: number;
}

export type StepEnded =
  /** Research. */
  | { how: "unchecked" }
  | { how: "passed" }
  /** Let pass as it was, which is not the same as passed. */
  | { how: "approved"; by: Judge; text: string };

/** How a fault shows. Both kinds must be fixed. */
export interface Evidence {
  /** Whether the Checker ran something that showed it, or only read the code. */
  seen: "reproduced" | "read";
  /** What to run or to read, to see it. */
  how: string;
}

/** Something a Checker found, such as `B1`. It must be fixed. Only older blueprints have suggestions, such as `S1`. */
export type BlueprintItem = BlueprintItemState & {
  id: string;
  text: string;
  /** The criterion or goal that does not hold, in its own words. `text` is then how the Checker knows. */
  criterion: string | null;
  /** How to see what the change breaks. Nothing else has any. */
  evidence: Evidence | null;
  /** What a later look said about the fix. */
  remark: string | null;
};

export type BlueprintItemState =
  /** It waits for the Operator's answer. */
  | { state: "open" }
  /** The Operator says it did something about it. */
  | { state: "fixed"; answer: string }
  /** The Operator says why it did nothing. */
  | { state: "declined"; answer: string }
  /** A later look agreed that it is fixed. */
  | { state: "resolved" }
  /** It was let pass as it is. */
  | { state: "accepted" };

export interface BlueprintsResponse {
  /** Those that are not over first, and the newest first among them. */
  blueprints: Blueprint[];
}

export type ActOnBlueprint =
  | { action: "continue"; hold: number; text?: string }
  | { action: "approve"; hold: number; text?: string }
  | { action: "refuse"; hold: number; text: string }
  | { action: "stop"; text: string };

// Walkthroughs

/** Counts from 1 in each worksite. Written `W12`. */
export type WalkthroughNumber = number;

/** A walkthrough as a list shows it. It never changes, and what people say about it does. */
export interface Walkthrough {
  worksite: WorksiteKey;
  number: WalkthroughNumber;
  /** The ticket whose work it shows. Comments go into its conversation. */
  ticket: TicketRef;
  title: string;
  author: Person;
  at: Millis;
  /** The newest walkthrough of the same ticket, when it is another one. */
  newer: WalkthroughNumber | null;
  stop_count: number;
  /** The comments that were sent, answers among them. */
  sent: number;
  /** The person's comments that wait to be sent. */
  unsent: number;
  /** What others wrote after `read_through`. */
  unread: number;
  /** The newest comment that the person has read, or 0. */
  read_through: number;
}

export interface WalkthroughsResponse {
  /** The newest first. */
  walkthroughs: Walkthrough[];
  /** What others wrote and the person has not read, in all that fit, also in those that the limit left out. */
  unread: number;
  /** The limit cut the list short. */
  more: boolean;
}

/** A walkthrough with all but the content of its files and the lines of its diff. */
export interface WalkthroughDetail {
  walkthrough: Walkthrough;
  /** Which change it shows. `null` for a plan of a Foreman, and for one from before this was kept. */
  shows: Compared | null;
  stops: Stop[];
  files: WalkthroughFile[];
  /** What the change did to each file, by path, and the files that a stop shows and that did not change. */
  changes: ChangedFile[];
  /** In the order of their numbers. */
  comments: Comment[];
}

/** What was compared, by the full ids of the commits. */
export type Compared =
  | { kind: "work"; from: string }
  | {
      kind: "commits";
      /** The addresses of its pull requests, as far as its maker gave them. */
      pulls: string[];
      /** `null` when it begins with the first commit there is. */
      from: string | null;
      /** The commit that it ends at. The same as `from` when nothing changed. */
      to: string;
    };

export interface Stop {
  title: string;
  /** Markdown. A letter such as `(A)` in front of a paragraph points at a place in one of the things. */
  words: string;
  show: Thing[];
}

/** Something that a stop shows, in at least one version. */
export type Thing = {
  /** Never empty. */
  name: string;
  /** Where it comes from, in a few words. May be empty. */
  from: string;
} & Shown;

export type Shown =
  /** A part of a file in the repository, whose lines are in the diff. `lines` is such as `10-32`, as the file is now. */
  | { kind: "code"; versions: Version<{ file: string; lines: string | null }>[] }
  | { kind: "text"; versions: Version<Source>[] }
  /** CSV with a head line. The first column names the row. */
  | { kind: "table"; versions: Version<Source>[] }
  /** CSV as for a table. The first column goes along the bottom, and each other one is a series. */
  | { kind: "chart"; draw: Draw; versions: Version<Source>[] }
  /** Mermaid. */
  | { kind: "diagram"; versions: Version<Source>[] }
  | { kind: "pictures"; versions: Version<{ steps: PictureStep[] }>[] }
  /** Begins with `http://` or `https://`. */
  | { kind: "link"; versions: Version<{ url: string }>[] }
  /** HTML of the agent's own. */
  | { kind: "page"; versions: Version<Source>[] };

export type Draw = "bars" | "lines";

export type Version<Content> = {
  /** Empty when there is only one and nobody named it. */
  name: string;
  /** The place that each letter points at, in words that stand there, or a number. */
  points: Record<string, string>;
} & Content;

/** A text, here or in a file of the walkthrough. */
export type Source = { text: string; file?: never } | { file: string; text?: never };

export interface PictureStep {
  /** A file of the walkthrough. */
  file: string;
  /** The caption. May be empty. */
  text: string;
}

export interface WalkthroughFile {
  /** As the things name it in `file`. */
  name: string;
  type: FileType;
  /** In bytes. */
  size: number;
}

/** What a file is, by its content alone. Text is any other in UTF-8, so also a web page. */
export type FileType =
  | "image/png"
  | "image/jpeg"
  | "image/gif"
  | "image/webp"
  | "image/svg+xml"
  | "text/plain";

/** `unchanged` is a file that a stop shows and that the change left alone. */
export type ChangeKind = "new" | "changed" | "removed" | "unchanged";

/**
 * Why some of a file is not there. `parts` has what changed and a few lines around that. `binary` and `too_large` have
 * no lines.
 */
export type Cut = "parts" | "binary" | "too_large";

/** A file of the diff without its lines. */
export interface ChangedFile {
  path: string;
  /** Where it was before, when it moved. */
  was: string | null;
  kind: ChangeKind;
  added: number;
  removed: number;
  /** `null` when the file is there as a whole. */
  cut: Cut | null;
  /** The first stop that shows it, from 1. `null` for a file that no stop names. */
  stop: number | null;
}

export type FileChange = Omit<ChangedFile, "stop"> & {
  /** One when the file is there as a whole, and none when it is empty. */
  parts: Part[];
};

/** Lines that follow each other. */
export interface Part {
  /** The number that its first line has now, or would have if it was removed. */
  now: number;
  /** The same, of the file before. */
  before: number;
  /** Each with its sign in front: `+` for a new line, `-` for a removed one and a space for one that stayed. */
  lines: string[];
}

export interface DiffResponse {
  files: FileChange[];
}

/** What a comment is about. Stops, things and versions are counted from 1. */
export type Place =
  | { on: "stop"; stop: number }
  /** Something that a stop shows, as a whole or at a place in it. Code is a `file`. */
  | { on: "thing"; stop: number; thing: number; version: number; at: Range<Spot> | null }
  /** A file of the repository, as a whole or at some of its lines. `stop` is where the person saw it, or `null`. */
  | { on: "file"; path: string; stop: number | null; at: Range<Line> | null }
  /** Another comment, which this one answers. */
  | { on: "comment"; number: number };

/** The first and the last of what is meant. For one alone they are the same. */
export interface Range<Of> {
  first: Of;
  last: Of;
}

/** A line, a row, a step, a box or a part of a page. */
export interface Spot {
  /** What stands there. May be empty where a number says which one it is. */
  words: string;
  /** From 1, in a text, a table, a chart or pictures. */
  number: number | null;
}

/** `before` is a removed line, in the numbers of the file as it was. */
export type Side = "now" | "before";

export interface Line {
  side: Side;
  number: number;
}

export interface Comment {
  /** Counts from 1 in its walkthrough. One that was taken back leaves a gap. */
  number: number;
  author: Person;
  place: Place;
  /** The place in words, as agents are told of it. */
  label: string;
  text: string;
  /** When it was written down. */
  at: Millis;
  /** `null` while only the person sees it. */
  sent_at: Millis | null;
}

export interface CommentsResponse {
  comments: Comment[];
}

export interface KeepComment {
  place: Place;
  text: string;
  /** As in `WritePost`. */
  key?: string | null;
}

export interface EditComment {
  text: string;
}

export interface ReadComments {
  /** The newest one that was on the screen. */
  through: number;
}

/** The comments that a post brought into its ticket. Their words are with the walkthrough. */
export interface SentComments {
  walkthrough: WalkthroughNumber;
  comments: number[];
}

// The outbox

/** Counts from 1 in each worksite. Written `O12`. */
export type OutboxNumber = number;

/** A text in the outbox as a list shows it. */
export interface OutboxText {
  worksite: WorksiteKey;
  number: OutboxNumber;
  /** The ticket that it belongs to. Comments go into its conversation. */
  ticket: TicketRef;
  /** The title of its newest version, as are the next two. */
  title: string;
  /** The person whom it is for if there is one, and else the place, such as `GitHub, issue 57`. */
  to: string;
  /** What it is for, in a sentence. */
  purpose: string;
  /** The agent that filed it. */
  author: Person;
  at: Millis;
  /** When its newest version was filed. */
  version_at: Millis;
  standing: OutboxStanding;
  /**
   * For how many milliseconds it could still be stopped when this was read, or `null` unless it is approved. Count from
   * there, since the clock of this device may be another one.
   */
  stop_within: number | null;
  /** The person's comments that wait to be sent. */
  unsent: number;
}

export interface OutboxStanding {
  /** The number of the newest version. Only that one is ever sent. */
  version: number;
  /** How often it was approved. */
  approvals: number;
  stage: OutboxStage;
}

/** `at` is when it came to that. */
export type OutboxStage =
  /** For the person. */
  | { state: "waiting" }
  /** The agent has the person's comments. */
  | { state: "returned"; at: Millis }
  /** It can still be stopped. */
  | { state: "approved"; at: Millis }
  | { state: "sending"; at: Millis }
  | { state: "sent"; at: Millis; told: Told }
  /** It could not be sent. */
  | { state: "not_sent"; at: Millis; told: Told }
  /** Nobody knows whether it was sent. `said` is what the command had printed until then. */
  | { state: "unknown"; at: Millis; because: Unsure; said: string }
  /** The person said no. `why` may be empty. */
  | { state: "refused"; at: Millis; why: string }
  | { state: "taken_back"; at: Millis };

/** Who says whether it was sent: the command, with what it printed, or the person, who looked there. */
export type Told = { by: "command"; said: string } | { by: "person" };

/**
 * Why nobody knows whether a text was sent. With `no_answer` the command said so itself. `moved` is a worksite that came
 * from another machine while the command ran there.
 */
export type Unsure = "no_answer" | "took_too_long" | "cut_off" | "moved";

export interface OutboxResponse {
  /** Those that are not over first, and the newest first among them. */
  texts: OutboxText[];
  /** The limit cut the list short. */
  more: boolean;
  /** How many need the person, also of those that the limit left out. */
  waiting: number;
}

export interface OutboxDetail {
  text: OutboxText;
  /** The newest last. That one is sent. */
  versions: TextVersion[];
  /** On every version, in the order of their numbers. */
  comments: TextComment[];
}

/** It never changes. */
export interface TextVersion {
  /** Counts from 1 in its text. */
  number: number;
  /** An agent, or the person when they edited it. */
  author: Person;
  at: Millis;
  content: TextContent;
}

export interface TextContent {
  title: string;
  to: string;
  /** Markdown. Its first sentence says what the text is for. */
  context: string;
  /** Markdown. Empty only where there are remarks. */
  text: string;
  remarks: Remark[];
  /** Markdown that backs the text. */
  evidence: string | null;
  /** What a shell runs to send it. May have several lines. */
  command: string;
  /** Whether Hopper ends the text with a line that says who has seen it. */
  last_line: boolean;
}

/** What a text says at one to three lines of a file. */
export interface Remark {
  path: string;
  side: Side;
  /** The numbers of its first and its last line on that side. */
  first: number;
  last: number;
  /** The full id of the commit whose change has these lines. */
  commit: string;
  /** Each line with its sign in front, as in `Part`. */
  code: string[];
  text: string;
  /** What somebody wrote there, where this answers it. */
  answers: { id: string; who: string; text: string } | null;
}

/** Lines of the version's Markdown, or one of its remarks. Both count from 1. */
export type TextPlace = { on: "text"; first: number; last: number } | { on: "remark"; number: number };

/** Only the person writes one. The next version is the answer. */
export interface TextComment {
  /** Counts from 1 in its text. One that was taken back leaves a gap. */
  number: number;
  /** The version that it is about. */
  version: number;
  place: TextPlace;
  /** The place in words, as agents are told of it. */
  label: string;
  text: string;
  /** When it was written down. */
  at: Millis;
  /** `null` while only the person sees it. */
  sent_at: Millis | null;
}

/** The comments on a text that a post brought into its ticket. Their words are with the text. */
export interface SentTextComments {
  text: OutboxNumber;
  comments: number[];
}

export interface KeepTextComment {
  version: number;
  place: TextPlace;
  text: string;
  /** As in `WritePost`. */
  key?: string | null;
}

/** `version` and `approvals` are those that were on the screen. */
export type ActOnText =
  /** Has it sent, for the first time or again. */
  | { action: "approve"; version: number; approvals: number }
  | { action: "stop" }
  /** Sends the comments that wait. */
  | { action: "send_back" }
  /** Says no for good. Comments that wait go along. */
  | { action: "refuse"; why?: string }
  /** Says whether it was sent, where nobody knew. */
  | { action: "settle"; approvals: number; was_sent: boolean }
  /** Makes a version from `on`. Remarks that are not named stay, and one without words is left out. */
  | { action: "edit"; on: number; text: string; remarks?: { number: number; text: string }[] };

// The live feed

export type ChangeBody =
  | { type: "ticket_filed"; number: TicketNumber }
  | { type: "ticket_moved"; number: TicketNumber; state: TicketState }
  | { type: "ticket_edited"; number: TicketNumber }
  /** `job_id` is `null` when the assignment was withdrawn. */
  | { type: "ticket_assigned"; number: TicketNumber; job_id: JobId | null }
  | { type: "scratchpad_changed"; entry: number }
  | { type: "worksite_added" }
  /** Another name or folder, or made inactive or active again. The entry has the folder of now. */
  | { type: "worksite_changed" }
  /** A routine was set up, changed, switched, taken away or handed over. */
  | { type: "routines_changed" }
  /** `ticket` is there in a ticket's conversation only. */
  | { type: "posted"; conversation_id: number; post_id: number; ticket?: TicketNumber }
  | { type: "channel_changed"; conversation_id: number }
  /** A new summary for the person took the place of the last one of a channel. */
  | { type: "summary_changed"; conversation_id: number }
  /** The person read a conversation, perhaps on another screen. */
  | { type: "read"; conversation_id: number }
  /** An agent took a post or answered it, or a file of it was cleared away. */
  | { type: "receipt"; conversation_id: number; post_id: number }
  /** An agent was opened or closed, or is in another state. */
  | { type: "agent_changed"; agent_id: AgentId }
  /** A Blueprint was filed, or anything about it is different. */
  | { type: "blueprint_changed"; blueprint_id: number }
  /** A walkthrough was made, or something about its comments is different. `ticket` is the one that it belongs to. */
  | { type: "walkthrough_changed"; number: WalkthroughNumber; ticket: TicketNumber }
  /** A text was put into the outbox, or anything about it or its comments is different. */
  | { type: "outbox_changed"; number: OutboxNumber; ticket: TicketNumber };

/** Something that changed. It names what to read again and carries no text that anyone wrote. */
export type Change = ChangeBody & {
  id: number;
  at: Millis;
  worksite: WorksiteKey;
};

/** The data of the feed's `ready` and `resync` events. */
export interface FeedPosition {
  cursor: number;
}

// Scratchpad

export interface Entry {
  /** Shown as `S12`. It counts by worksite. */
  id: number;
  floor_id: FloorId;
  text: string;
  /** Left out of a search's answer. */
  evidence?: string;
  standing_rule: boolean;
  at: Millis;
  struck_at: Millis | null;
  struck_reason: string | null;
}

export interface EntriesResponse {
  entries: Entry[];
  /** How many more matched than the limit allowed. */
  more: number;
}

/** Everything that does not go on without the person, in every worksite. */
export interface WaitingResponse {
  /** Blueprints that are held, oldest first. */
  blueprints: Blueprint[];
  /** Those that are blocked, failed or ended, and those that stopped with open work and wait for nothing. */
  agents: Agent[];
}
