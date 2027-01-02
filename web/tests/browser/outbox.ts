import type {
  ActOnText,
  EditComment,
  KeepTextComment,
  OutboxDetail,
  OutboxResponse,
  OutboxStage,
  OutboxText,
  Person,
  TextComment,
  TextContent,
  TextPlace,
  TextVersion,
  TicketRef,
} from "../../src/wire";
import { type Call, Refused } from "./stand-in";

/** What an agent files. The rest is as most texts have it. */
export type MadeText = Partial<TextContent> & { at?: number };

interface Stored {
  worksite: string;
  number: number;
  ticket: number;
  author: Person;
  at: number;
  approvals: number;
  stage: OutboxStage;
  versions: TextVersion[];
  comments: TextComment[];
  /** The number that the last comment got. One that is taken back leaves a gap. */
  last: number;
}

const HUMAN: Person = { kind: "human" };
const STOP_FOR = 5000;
const MAX_WHY = 2000;
const MAX_COMMENT = 2000;
/** So many comments can wait on one text. */
const MOST_WAIT = 50;

const isOpen = ({ state }: OutboxStage) =>
  state === "waiting" || state === "returned" || state === "not_sent";
const isOver = ({ state }: OutboxStage) =>
  state === "sent" || state === "refused" || state === "taken_back";
const needsPerson = ({ state }: OutboxStage) =>
  state === "waiting" || state === "not_sent" || state === "unknown";

const newest = ({ versions }: Stored) => versions.at(-1) as TextVersion;
const unsent = ({ comments }: Stored) => comments.filter(({ sent_at }) => sent_at === null);

function checkPlace(place: TextPlace, { text, remarks }: TextContent): void {
  const lines = text.split("\n");
  const isThere =
    place.on === "remark"
      ? remarks[place.number - 1] !== undefined
      : place.first >= 1 &&
        place.last <= lines.length &&
        lines.slice(place.first - 1, place.last).some((line) => line.trim());
  if (!isThere) throw new Refused("invalid", "that place is not in this version");
}

function commentWords(raw: string): string {
  const text = raw.trim();
  if (text && [...text].length <= MAX_COMMENT) return text;
  throw new Refused("invalid", `a comment has 1 to ${MAX_COMMENT} characters`);
}

/** A place in words, as the server makes them. */
function labelOf(place: TextPlace, version: number, { text, remarks }: TextContent): string {
  const range = (first: number, last: number) =>
    first === last ? `line ${first}` : `lines ${first}-${last}`;
  if (place.on === "remark") {
    const { path = "", first = 0, last = 0 } = remarks[place.number - 1] ?? {};
    return `Version ${version}, remark ${place.number} at ${path}, ${range(first, last)}`;
  }
  const lines = text.split("\n").slice(place.first - 1, place.last);
  const words = lines.find((line) => line.trim())?.trim();
  return `Version ${version}, ${range(place.first, place.last)} "${words}"`;
}

/**
 * The outbox of a stand-in server. What it refuses is what `crates/domain/src/outbox/standing.rs` refuses. It sends
 * nothing: a test says when the command starts, and what comes of it.
 */
export class Outbox {
  private readonly all: Stored[] = [];
  /** What was kept with each key, and in which text. */
  private readonly keys = new Map<string, { in: Stored; comment: TextComment }>();

  constructor(
    private readonly ticketRef: (worksite: string, number: number) => TicketRef,
    private readonly changed: (one: { worksite: string; number: number; ticket: number }) => void,
    /** Whether its worksite is active. */
    private readonly isHere: (one: { worksite: string }) => boolean,
  ) {}

  add(worksite: string, ticket: number, author: Person, made: MadeText): number {
    const number = this.all.filter((one) => one.worksite === worksite).length + 1;
    const { at = Date.now(), ...given } = made;
    const content: TextContent = {
      title: `Text ${number}`,
      to: "Mika Sund",
      context: "Answers a question.",
      text: remarksOnly(given) ? "" : "Hello Mika.",
      remarks: [],
      evidence: null,
      command: "gh issue comment 57 --body-file -",
      last_line: true,
      ...given,
    };
    const stored: Stored = {
      worksite,
      number,
      ticket,
      author,
      at,
      approvals: 0,
      stage: { state: "waiting" },
      versions: [{ number: 1, author, at, content }],
      comments: [],
      last: 0,
    };
    this.all.push(stored);
    this.changed(stored);
    return number;
  }

  /** The agent files the next version. */
  rewrite(worksite: string, number: number, made: MadeText): void {
    const found = this.find(worksite, number);
    this.checkOpen(found);
    const { at, ...content } = made;
    this.file(found, found.author, { ...newest(found).content, ...content }, at);
  }

  /** What became of it, as if its command had run or its agent had acted. */
  set(worksite: string, number: number, stage: OutboxStage): void {
    const found = this.find(worksite, number);
    const isLater = ["sending", "sent", "not_sent", "unknown"].includes(stage.state);
    if (isLater && found.approvals === 0) found.approvals = 1;
    found.stage = stage;
    this.changed(found);
  }

  detail(worksite: string, number: number): OutboxDetail {
    const found = this.find(worksite, number);
    return { text: this.line(found), versions: found.versions, comments: found.comments };
  }

  /** Every text, for whoever plays what happens to them. */
  texts(): OutboxText[] {
    return this.all.map((one) => this.line(one));
  }

  private file(stored: Stored, author: Person, content: TextContent, at = Date.now()): void {
    stored.versions.push({ number: newest(stored).number + 1, author, at, content });
    stored.stage = { state: "waiting" };
    this.changed(stored);
  }

  private find(worksite: string, number: number): Stored {
    const found = this.all.find((one) => one.worksite === worksite && one.number === number);
    if (!found) throw new Refused("not_found", `there is no text O${number}`);
    return found;
  }

  private line(stored: Stored): OutboxText {
    const { worksite, number, ticket, author, at, approvals, stage } = stored;
    const { number: version, at: version_at, content } = newest(stored);
    const plain = content.context.replace(/\[([^\]]+)\]\([^)]+\)/g, "$1");
    const left = stage.state === "approved" ? stage.at + STOP_FOR - Date.now() : null;
    return {
      worksite,
      number,
      ticket: this.ticketRef(worksite, ticket),
      title: content.title,
      to: content.to,
      purpose: /^.*?[.!?](?=\s|$)/.exec(plain)?.[0] ?? plain,
      author,
      at,
      version_at,
      standing: { version, approvals, stage },
      stop_within: left === null ? null : Math.max(0, left),
      unsent: unsent(stored).length,
    };
  }

  private list(query: URLSearchParams): OutboxResponse {
    const ticket = Number(query.get("ticket"));
    const found = this.all
      .filter((one) =>
        query.has("worksite") ? one.worksite === query.get("worksite") : this.isHere(one),
      )
      .filter((one) => !ticket || one.ticket === ticket)
      .sort((a, b) => Number(isOver(a.stage)) - Number(isOver(b.stage)) || b.at - a.at);
    const limit = Number(query.get("limit") ?? 100);
    return {
      texts: found.slice(0, limit).map((one) => this.line(one)),
      more: found.length > limit,
      waiting: found.filter(({ stage }) => needsPerson(stage)).length,
    };
  }

  private checkOpen({ stage }: Stored): void {
    if (isOpen(stage)) return;
    const why: Partial<Record<OutboxStage["state"], string>> = {
      approved: "the person approved that text and it is about to be sent: only they can stop it",
      sending: "that text is being sent: wait until it is known what came of it",
      unknown: "nobody knows whether that text was sent: the person has to look there first",
    };
    throw new Refused("conflict", why[stage.state] ?? "that text stays as it is: file another one");
  }

  private checkNewest(stored: Stored, version: number): void {
    const now = newest(stored).number;
    if (version === now) return;
    throw new Refused("conflict", `version ${now} is the newest now: read that one first`);
  }

  private checkSeen({ approvals }: Stored, seen: number): void {
    if (seen === approvals) return;
    throw new Refused(
      "conflict",
      "that text was approved since you looked: look at it again, and then decide",
    );
  }

  private act(stored: Stored, act: ActOnText): void {
    const at = Date.now();
    const { state } = stored.stage;
    switch (act.action) {
      case "approve":
        if (state !== "unknown") this.checkOpen(stored);
        this.checkNewest(stored, act.version);
        this.checkSeen(stored, act.approvals);
        if (!this.isHere(stored)) {
          throw new Refused("conflict", "that worksite is inactive: make it active first");
        }
        if (unsent(stored).length > 0) {
          throw new Refused(
            "conflict",
            "you have comments on that text that were not sent: send it back with them, or remove them first",
          );
        }
        stored.approvals += 1;
        stored.stage = { state: "approved", at };
        break;
      case "stop":
        if (state !== "approved") {
          const isLate = state === "sending" || state === "sent" || state === "unknown";
          throw new Refused(
            "conflict",
            isLate
              ? "it is too late to stop that text: look at what came of it"
              : "that text is not about to be sent: there is nothing to stop",
          );
        }
        stored.stage = { state: "waiting" };
        break;
      case "send_back":
        if (state !== "taken_back" || unsent(stored).length === 0) this.checkOpen(stored);
        if (unsent(stored).length === 0) {
          throw new Refused("conflict", "there is no comment to send back: write one first");
        }
        for (const one of unsent(stored)) one.sent_at = at;
        if (state !== "taken_back") stored.stage = { state: "returned", at };
        break;
      case "refuse": {
        this.checkOpen(stored);
        const why = (act.why ?? "").trim();
        if ([...why].length > MAX_WHY) {
          throw new Refused("invalid", `why you say no has at most ${MAX_WHY} characters`);
        }
        for (const one of unsent(stored)) one.sent_at = at;
        stored.stage = { state: "refused", at, why };
        break;
      }
      case "settle":
        if (state !== "unknown") {
          throw new Refused("conflict", "nobody has to say whether that text was sent");
        }
        this.checkSeen(stored, act.approvals);
        stored.stage = { state: act.was_sent ? "sent" : "not_sent", at, told: { by: "person" } };
        break;
      case "edit": {
        this.checkOpen(stored);
        this.checkNewest(stored, act.on);
        const { content } = newest(stored);
        const words = new Map(act.remarks?.map(({ number, text }) => [number, text.trim()]));
        const remarks = content.remarks
          .map((one, index) => ({ ...one, text: words.get(index + 1) ?? one.text }))
          .filter(({ text }) => text);
        const text = act.text.trim();
        if (!text && remarks.length === 0) {
          throw new Refused("invalid", "nothing is left of that text: say no to it instead");
        }
        const next = { ...content, text, remarks };
        if (JSON.stringify(next) !== JSON.stringify(content)) this.file(stored, HUMAN, next);
        return;
      }
    }
    this.changed(stored);
  }

  private waitingComment(stored: Stored, number: number): TextComment {
    const found = stored.comments.find((one) => one.number === number);
    if (!found) throw new Refused("not_found", "there is no comment with that number");
    if (found.sent_at !== null) throw new Refused("conflict", "that comment was sent already");
    return found;
  }

  /** What the person wrote down, and has not sent. */
  comment(worksite: string, number: number, comment: KeepTextComment): TextComment {
    return this.keep(this.find(worksite, number), comment);
  }

  private keep(stored: Stored, { version, place, text, key }: KeepTextComment): TextComment {
    const again = key ? this.keys.get(key) : undefined;
    if (again?.in === stored) return again.comment;
    if (again) throw new Refused("conflict", "that key was used for another comment");
    this.checkOpen(stored);
    if (unsent(stored).length >= MOST_WAIT) {
      throw new Refused("conflict", `${MOST_WAIT} comments wait already: send them first`);
    }
    const content = stored.versions.find(({ number }) => number === version)?.content;
    if (!content) throw new Refused("not_found", "that text has no such version");
    checkPlace(place, content);
    const words = commentWords(text);
    stored.last += 1;
    const label = labelOf(place, version, content);
    const at = Date.now();
    const comment = { number: stored.last, version, place, label, text: words, at, sent_at: null };
    stored.comments.push(comment);
    if (key) this.keys.set(key, { in: stored, comment });
    this.changed(stored);
    return comment;
  }

  route({ method, path, query, body }: Call): { answer: unknown } | null {
    if (method === "GET" && path === "/api/v1/outbox") return { answer: this.list(query) };
    const [, id, verb = "", comment] =
      /^\/api\/v1\/outbox\/(\d+)(?:\/(\w+)(?:\/(\d+))?)?$/.exec(path) ?? [];
    if (!id) return null;
    const worksite = query.get("worksite") ?? "";
    const found = this.find(worksite, Number(id));
    if (comment) {
      const one = this.waitingComment(found, Number(comment));
      if (method === "PATCH") one.text = commentWords((body as EditComment).text);
      else found.comments.splice(found.comments.indexOf(one), 1);
      this.changed(found);
      return { answer: method === "PATCH" ? one : undefined };
    }
    switch (`${method} ${verb}`) {
      case "GET ":
        return { answer: this.detail(worksite, found.number) };
      case "POST act":
        this.act(found, body as ActOnText);
        return { answer: this.detail(worksite, found.number) };
      case "POST comments":
        return { answer: this.keep(found, body as KeepTextComment) };
      default:
        return null;
    }
  }
}

const remarksOnly = ({ remarks, text }: MadeText) => text === undefined && !!remarks?.length;
