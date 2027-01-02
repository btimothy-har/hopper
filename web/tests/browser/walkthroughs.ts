import type {
  ChangedFile,
  DiffResponse,
  FileChange,
  FileType,
  Person,
  Stop,
  TicketRef,
  Walkthrough,
  WalkthroughDetail,
  WalkthroughsResponse,
} from "../../src/wire";
import { type Call, Refused } from "./stand-in";

/** What a walkthrough is made of. */
export interface MadeWalkthrough {
  title: string;
  stops: Stop[];
  files?: { name: string; type: FileType; content: Buffer | string }[];
  changes?: FileChange[];
  /** How many comments the person has not read. */
  unread?: number;
}

type Stored = Required<Omit<MadeWalkthrough, "unread">> & {
  unread?: number;
  worksite: string;
  number: number;
  ticket: number;
  author: Person;
  at: number;
};

/** The walkthroughs of a stand-in server, as `references/api.md` describes them. */
export class Walkthroughs {
  private readonly all: Stored[] = [];

  constructor(private readonly ticketRef: (worksite: string, number: number) => TicketRef) {}

  add(worksite: string, ticket: number, author: Person, made: MadeWalkthrough): number {
    const number = this.all.filter((one) => one.worksite === worksite).length + 1;
    const at = Date.now();
    this.all.push({ files: [], changes: [], ...made, worksite, number, ticket, author, at });
    return number;
  }

  private find(worksite: string, number: number): Stored {
    const found = this.all.find((one) => one.worksite === worksite && one.number === number);
    if (!found) throw new Refused("not_found", `there is no walkthrough W${number}`);
    return found;
  }

  private line({
    worksite,
    number,
    ticket,
    title,
    author,
    at,
    stops,
    unread = 0,
  }: Stored): Walkthrough {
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
      sent: 0,
      unsent: 0,
      unread,
      read_through: 0,
    };
  }

  private detail(stored: Stored): WalkthroughDetail {
    const { stops, files, changes } = stored;
    const stopOf = (path: string) => {
      const found = stops.findIndex(({ show }) =>
        show.some((one) => one.kind === "code" && one.versions.some(({ file }) => file === path)),
      );
      return found < 0 ? null : found + 1;
    };
    return {
      walkthrough: this.line(stored),
      shows: null,
      stops,
      files: files.map(({ name, type, content }) => ({ name, type, size: content.length })),
      changes: changes.map(
        ({ parts: _, ...one }): ChangedFile => ({ ...one, stop: stopOf(one.path) }),
      ),
      comments: [],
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

  route({ method, path, query }: Call): { answer: unknown } | null {
    if (method === "GET" && path === "/api/v1/walkthroughs") return { answer: this.list(query) };
    const [, id, verb = ""] = /^\/api\/v1\/walkthroughs\/(\d+)(?:\/(\w+))?$/.exec(path) ?? [];
    if (!id) return null;
    const found = this.find(query.get("worksite") ?? "", Number(id));
    switch (`${method} ${verb}`) {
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
