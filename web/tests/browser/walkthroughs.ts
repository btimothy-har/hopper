import type {
  ChangedFile,
  Comment,
  CommentsResponse,
  Compared,
  DiffResponse,
  EditComment,
  FileChange,
  FileType,
  KeepComment,
  Person,
  Place,
  ReadComments,
  Stop,
  TicketRef,
  Walkthrough,
  WalkthroughDetail,
  WalkthroughsResponse,
} from "../../src/wire";
import { type Call, Refused } from "./stand-in";

/** What a walkthrough is made of. */
export interface MadeWalkthrough {
  /** When it was made, if not now. */
  at?: number;
  title: string;
  stops: Stop[];
  files?: { name: string; type: FileType; content: Buffer | string }[];
  changes?: FileChange[];
  shows?: Compared | null;
}

type Stored = Required<MadeWalkthrough> & {
  comments: Comment[];
  /** The number that the last one got. One that is taken back leaves a gap. */
  last: number;
  readThrough: number;
  worksite: string;
  number: number;
  ticket: number;
  author: Person;
  at: number;
};

/** A place in words, much as the server makes them. */
function labelOf(place: Place, stops: Stop[]): string {
  const inStop = "stop" in place && place.stop ? [`Stop ${place.stop}`] : [];
  switch (place.on) {
    case "stop":
      return `Stop ${place.stop}`;
    case "comment":
      return `Answer to comment ${place.number}`;
    case "file": {
      const { first, last } = place.at ?? {};
      const lines = first?.number === last?.number ? `line ${first?.number}` : "lines";
      const range = lines === "lines" ? `lines ${first?.number}-${last?.number}` : lines;
      return [...inStop, place.path, ...(first ? [range] : [])].join(", ");
    }
    case "thing": {
      const thing = stops[place.stop - 1]?.show[place.thing - 1];
      const version = thing?.versions[place.version - 1]?.name;
      const at = place.at?.first;
      const words = at && [at.number, at.words && `"${at.words}"`].filter(Boolean).join(" ");
      return [...inStop, `"${thing?.name}"`, version, words].filter(Boolean).join(", ");
    }
  }
}

/** The walkthroughs of a stand-in server, as `references/api.md` describes them. */
export class Walkthroughs {
  private readonly all: Stored[] = [];
  /** What was kept with each key, so that trying again writes nothing twice. */
  private readonly keys = new Map<string, Comment>();

  constructor(
    private readonly ticketRef: (worksite: string, number: number) => TicketRef,
    /** Something about a walkthrough is different. */
    private readonly changed: (one: { worksite: string; number: number; ticket: number }) => void,
    /** The post that says what was sent. */
    private readonly post: (worksite: string, ticket: number, text: string) => void,
  ) {}

  add(worksite: string, ticket: number, author: Person, made: MadeWalkthrough): number {
    const number = this.all.filter((one) => one.worksite === worksite).length + 1;
    const defaults = { files: [], changes: [], shows: null, at: Date.now() };
    const stored = { ...defaults, ...made, worksite, number, ticket, author };
    this.all.push({ ...stored, comments: [], last: 0, readThrough: 0 });
    return number;
  }

  /** What an agent says, which is sent at once. */
  say(worksite: string, number: number, author: Person, place: Place, text: string): Comment {
    const stored = this.find(worksite, number);
    return this.write(stored, author, place, text, Date.now());
  }

  /** What a walkthrough holds, in the order of the numbers. */
  comments(worksite: string, number: number): Comment[] {
    return this.find(worksite, number).comments;
  }

  /** Comments of the person that no agent has said anything to since. */
  unanswered(): { worksite: string; number: number; comment: Comment; author: Person }[] {
    return this.all.flatMap(({ worksite, number, comments, author }) => {
      const over = (one: Comment) => (one.place.on === "comment" ? one.place.number : one.number);
      const last = new Map(
        comments.filter(({ sent_at }) => sent_at !== null).map((one) => [over(one), one]),
      );
      return [...last.values()]
        .filter((one) => one.author.kind === "human")
        .map((comment) => ({ worksite, number, comment, author }));
    });
  }

  private write(
    stored: Stored,
    author: Person,
    place: Place,
    text: string,
    sent_at: number | null,
  ): Comment {
    stored.last += 1;
    const label = labelOf(place, stored.stops);
    const comment = { number: stored.last, author, place, label, text, at: Date.now(), sent_at };
    stored.comments.push(comment);
    this.changed(stored);
    return comment;
  }

  private waiting(stored: Stored, number: number): Comment {
    const found = stored.comments.find((one) => one.number === number);
    if (!found) throw new Refused("not_found", "there is no comment with that number");
    if (found.sent_at !== null) throw new Refused("conflict", "that comment was sent already");
    return found;
  }

  private send(stored: Stored): CommentsResponse {
    const waiting = stored.comments.filter(({ sent_at }) => sent_at === null);
    for (const one of waiting) one.sent_at = Date.now();
    if (waiting.length > 0) {
      const names = waiting.map(({ number }) => number).join(", ");
      this.post(stored.worksite, stored.ticket, `Comments ${names} on W${stored.number}.`);
      this.changed(stored);
    }
    return { comments: stored.comments };
  }

  private find(worksite: string, number: number): Stored {
    const found = this.all.find((one) => one.worksite === worksite && one.number === number);
    if (!found) throw new Refused("not_found", `there is no walkthrough W${number}`);
    return found;
  }

  private line(stored: Stored): Walkthrough {
    const { worksite, number, ticket, title, author, at, stops, comments, readThrough } = stored;
    const unsent = comments.filter(({ sent_at }) => sent_at === null).length;
    const newest = this.all.findLast((one) => one.worksite === worksite && one.ticket === ticket);
    return {
      worksite,
      number,
      ticket: this.ticketRef(worksite, ticket),
      title,
      author,
      at,
      newer: newest && newest.number !== number ? newest.number : null,
      stop_count: stops.length,
      sent: comments.length - unsent,
      unsent,
      unread: comments.filter((one) => one.author.kind !== "human" && one.number > readThrough)
        .length,
      read_through: readThrough,
    };
  }

  private detail(stored: Stored): WalkthroughDetail {
    const { stops, files, changes, shows } = stored;
    const stopOf = (path: string) => {
      const found = stops.findIndex(({ show }) =>
        show.some((one) => one.kind === "code" && one.versions.some(({ file }) => file === path)),
      );
      return found < 0 ? null : found + 1;
    };
    return {
      walkthrough: this.line(stored),
      shows,
      stops,
      files: files.map(({ name, type, content }) => ({ name, type, size: content.length })),
      changes: changes.map(
        ({ parts: _, ...one }): ChangedFile => ({ ...one, stop: stopOf(one.path) }),
      ),
      comments: stored.comments,
    };
  }

  /** The bytes of a file, or nothing when the address is another one. */
  file(path: string, query: URLSearchParams): { type: string; content: Buffer | string } | null {
    const number = /^\/api\/v1\/walkthroughs\/(\d+)\/file$/.exec(path)?.[1];
    if (!number) return null;
    const { files } = this.find(query.get("worksite") ?? "", Number(number));
    const found = files.find(({ name }) => name === query.get("name"));
    if (!found) throw new Refused("not_found", "this walkthrough has no file of that name");
    return found;
  }

  /** The real search also finds words that are spelled roughly. */
  private list(query: URLSearchParams): WalkthroughsResponse {
    const ticket = Number(query.get("ticket"));
    const words = (query.get("search") ?? "").toLowerCase().split(/\s+/);
    const found = this.all
      .filter(({ worksite }) => !query.has("worksite") || worksite === query.get("worksite"))
      .filter((one) => !ticket || one.ticket === ticket)
      .map((one) => ({ line: this.line(one), stops: one.stops }))
      .filter(({ line, stops }) => {
        const told = [
          `W${line.number}`,
          line.title,
          line.ticket.title,
          ...stops.map((stop) => stop.title),
        ];
        return words.every((word) => told.join(" ").toLowerCase().includes(word));
      })
      .map(({ line }) => line);
    const unread = found.reduce((sum, one) => sum + one.unread, 0);
    const limit = Number(query.get("limit") ?? 100);
    return { walkthroughs: found.reverse().slice(0, limit), more: found.length > limit, unread };
  }

  route({ method, path, query, body }: Call): { answer: unknown } | null {
    if (method === "GET" && path === "/api/v1/walkthroughs") return { answer: this.list(query) };
    const [, id, verb = "", comment] =
      /^\/api\/v1\/walkthroughs\/(\d+)(?:\/(\w+)(?:\/(\d+))?)?$/.exec(path) ?? [];
    if (!id) return null;
    const found = this.find(query.get("worksite") ?? "", Number(id));
    if (comment) {
      const one = this.waiting(found, Number(comment));
      if (method === "PATCH") one.text = (body as EditComment).text;
      else found.comments.splice(found.comments.indexOf(one), 1);
      this.changed(found);
      return { answer: method === "PATCH" ? one : undefined };
    }
    switch (`${method} ${verb}`) {
      case "POST comments": {
        const { place, text, key } = body as KeepComment;
        const again = key ? this.keys.get(key) : undefined;
        const answer = again ?? this.write(found, { kind: "human" }, place, text, null);
        if (key) this.keys.set(key, answer);
        return { answer };
      }
      case "POST send":
        return { answer: this.send(found) };
      case "POST read":
        found.readThrough = Math.max(found.readThrough, (body as ReadComments).through);
        this.changed(found);
        return { answer: undefined };
      case "GET ":
        return { answer: this.detail(found) };
      case "GET diff": {
        const wanted = query.get("path");
        const files = found.changes.filter((one) => wanted === null || one.path === wanted);
        if (wanted !== null && files.length === 0) {
          throw new Refused("not_found", "that file is not in the diff of this walkthrough");
        }
        return { answer: { files } satisfies DiffResponse };
      }
      default:
        return null;
    }
  }
}
