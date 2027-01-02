import { randomUUID } from "node:crypto";
import { readFileSync } from "node:fs";
import { readFile } from "node:fs/promises";
import { createServer, type IncomingMessage, type Server, type ServerResponse } from "node:http";
import type { AddressInfo } from "node:net";
import { extname, join, normalize } from "node:path";
import type { ChangeBody, ErrorKind, SignIn, SignInByLink } from "../../src/wire";
import type { Bench } from "../bench/samples";
import { Workspace } from "./workspace";

const FILES = join(import.meta.dirname, "../../.test");
const TYPES: Record<string, string> = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript",
  ".css": "text/css",
  ".svg": "image/svg+xml",
  ".png": "image/png",
};

const SERVED = readFileSync(join(import.meta.dirname, "../../../crates/server/src/web.rs"), "utf8");

/** What the server says a page may do, as its source has it. */
function policy(name: "POLICY" | "CLOSED_POLICY"): string {
  const [, text] = new RegExp(`const ${name}: &str = "([^"]+)";`).exec(SERVED) ?? [];
  if (!text) throw new Error(`There is no ${name} in web.rs.`);
  return text.replace(/\\\n\s*/g, "");
}
const STATUS: Record<ErrorKind, number> = {
  invalid: 400,
  unauthorized: 401,
  forbidden: 403,
  not_found: 404,
  conflict: 409,
  unavailable: 503,
  internal: 500,
};

/** Thrown by a route to refuse, as `references/api.md` describes. */
export class Refused extends Error {
  constructor(
    readonly kind: ErrorKind,
    message: string,
  ) {
    super(message);
  }
}

export interface Call {
  method: string;
  path: string;
  query: URLSearchParams;
  body: unknown;
}

/** Answers like the server in `references/api.md`, from memory. What it holds outlives `stop`, as a database would. */
export class StandIn {
  /** Every request to the API, as `GET /api/v1/me`. */
  readonly calls: string[] = [];
  readonly feeds = new Set<ServerResponse>();
  readonly workspace = new Workspace((change) => this.tell(change));
  /**
   * Carries out the next write and then breaks off in the middle of its answer. Without a first byte, a browser may
   * send the write again by itself.
   */
  loseNextAnswer = false;
  /** What is drawn on the bench, by the name in its address. */
  readonly benches = new Map<string, Bench>();
  private readonly sessions = new Set<string>();
  private server: Server | null = null;
  private port = 0;
  private lastChange = 0;

  get url(): string {
    return `http://127.0.0.1:${this.port}`;
  }

  async start(): Promise<void> {
    const server = createServer((request, response) => {
      this.answer(request, response).catch((error: Error) => {
        const kind = error instanceof Refused ? error.kind : "internal";
        this.json(response, STATUS[kind], { error: kind, message: error.message });
      });
    });
    this.server = server;
    await new Promise<void>((resolve) => server.listen(this.port, "127.0.0.1", resolve));
    this.port = (server.address() as AddressInfo).port;
  }

  /** Ends at once and cuts every connection, as a killed server does. */
  async stop(): Promise<void> {
    const server = this.server;
    if (!server) return;
    this.server = null;
    this.feeds.clear();
    await new Promise<void>((resolve) => {
      server.close(() => resolve());
      server.closeAllConnections();
    });
  }

  newSession(): string {
    const session = randomUUID();
    this.sessions.add(session);
    return session;
  }

  endSessions(): void {
    this.sessions.clear();
    for (const feed of this.feeds) feed.end();
  }

  tell(change: ChangeBody & { worksite: string }): void {
    this.lastChange += 1;
    const data = JSON.stringify({ id: this.lastChange, at: Date.now(), ...change });
    for (const feed of this.feeds) {
      feed.write(`id: ${this.lastChange}\nevent: change\ndata: ${data}\n\n`);
    }
  }

  private route(call: Call): unknown {
    if (call.method === "GET" && call.path === "/api/v1/me") return { person: { kind: "human" } };
    if (call.method === "POST" && call.path === "/api/v1/sign-out") {
      this.endSessions();
      return undefined;
    }
    const found = this.workspace.route(call);
    if (!found) throw new Refused("not_found", "there is nothing at this address");
    return found.answer;
  }

  private async answer(request: IncomingMessage, response: ServerResponse): Promise<void> {
    const url = new URL(request.url ?? "/", this.url);
    if (url.pathname === "/sign-in") return this.file("/", response);
    if (url.pathname.startsWith("/bench/")) return this.bench(url.pathname, response);
    if (!url.pathname.startsWith("/api/")) return this.file(url.pathname, response);

    const method = request.method ?? "GET";
    this.calls.push(`${method} ${url.pathname}`);
    if (method === "POST" && url.pathname === "/api/v1/sign-in") {
      return this.signInWithCode(request, response);
    }
    if (method === "POST" && url.pathname === "/api/v1/sign-in-by-link") {
      return this.signInByLink(request, response);
    }
    const session = /hopper_session=([^;]+)/.exec(request.headers.cookie ?? "")?.[1];
    if (!session || !this.sessions.has(session)) {
      throw new Refused("unauthorized", "sign in first");
    }
    if (url.pathname === "/api/v1/changes") return this.feed(request, response);

    const chunks: Buffer[] = [];
    for await (const chunk of request) chunks.push(chunk);
    const sent = Buffer.concat(chunks);
    if (url.pathname.startsWith("/api/v1/attachments")) {
      if (method === "GET") {
        const { type, content } = this.workspace.fileOf(url.pathname.split("/").at(-1) ?? "");
        response.writeHead(200, { "Content-Type": type }).end(content);
        return;
      }
      return this.json(
        response,
        200,
        this.workspace.keep(url.searchParams.get("name") ?? "", sent),
      );
    }
    if (method === "GET" && url.pathname.startsWith("/api/v1/exports/")) {
      response.writeHead(200, { "Content-Disposition": "attachment" }).end("a worksite");
      return;
    }
    if (url.pathname === "/api/v1/imports") {
      return this.json(response, 200, this.workspace.lookInto(sent.toString()));
    }
    const text = sent.toString();
    const body = text ? JSON.parse(text) : undefined;
    const answer = this.route({ method, path: url.pathname, query: url.searchParams, body });
    if (this.loseNextAnswer && method !== "GET" && !url.pathname.endsWith("/read")) {
      this.loseNextAnswer = false;
      response.writeHead(200, { "Content-Length": 1000 });
      response.write("{", () => request.socket.destroy());
      return;
    }
    if (answer === undefined) response.writeHead(204).end();
    else this.json(response, 200, answer);
  }

  private feed(request: IncomingMessage, response: ServerResponse): void {
    response.writeHead(200, { "Content-Type": "text/event-stream", "Cache-Control": "no-store" });
    response.write(`event: ready\ndata: {"cursor":${this.lastChange}}\n\n`);
    this.feeds.add(response);
    request.on("close", () => this.feeds.delete(response));
  }

  /** The code `012345` is always open. */
  private async signInWithCode(request: IncomingMessage, response: ServerResponse): Promise<void> {
    const chunks: Buffer[] = [];
    for await (const chunk of request) chunks.push(chunk);
    const { code } = JSON.parse(Buffer.concat(chunks).toString()) as SignIn;
    if (code.replace(/[\s-]/g, "") !== "012345") {
      throw new Refused(
        "forbidden",
        "that code is wrong, used or too old: run `hopper code` on the machine for a new one",
      );
    }
    response.writeHead(204, { "Set-Cookie": this.cookie() }).end();
  }

  private cookie(): string {
    return `hopper_session=${this.newSession()}; HttpOnly; SameSite=Lax; Path=/`;
  }

  /** The link with `good` always works. */
  private async signInByLink(request: IncomingMessage, response: ServerResponse): Promise<void> {
    const chunks: Buffer[] = [];
    for await (const chunk of request) chunks.push(chunk);
    const { token } = JSON.parse(Buffer.concat(chunks).toString()) as SignInByLink;
    if (token !== "good") {
      throw new Refused("forbidden", "that link was used already or is too old: make a new one");
    }
    response.writeHead(204, { "Set-Cookie": this.cookie() }).end();
  }

  private async bench(path: string, response: ServerResponse): Promise<void> {
    const [, , name = "", file] = decodeURIComponent(path).split("/");
    const bench = this.benches.get(name);
    if (!bench) throw new Refused("not_found", "there is no such bench");
    if (!file) return this.json(response, 200, { ...bench, files: {} });
    const content = bench.files[file];
    if (content === undefined) throw new Refused("not_found", "there is no such file");
    const type = /^image/.exec(TYPES[extname(file)] ?? "") ? TYPES[extname(file)] : "text/plain";
    response.writeHead(200, { "Content-Type": type, "X-Content-Type-Options": "nosniff" });
    response.end(content);
  }

  private async file(path: string, response: ServerResponse): Promise<void> {
    const name = normalize(path === "/" ? "/index.html" : path);
    try {
      const content = await readFile(join(FILES, name));
      const type = TYPES[extname(name)] ?? "application/octet-stream";
      const allowed = policy(name === "/closed-page.html" ? "CLOSED_POLICY" : "POLICY");
      const headers = { "Content-Type": type, "Content-Security-Policy": allowed };
      response.writeHead(200, headers).end(content);
    } catch {
      response.writeHead(404).end();
    }
  }

  private json(response: ServerResponse, status: number, body: unknown): void {
    if (response.headersSent) return;
    response.writeHead(status, { "Content-Type": "application/json", "Cache-Control": "no-store" });
    response.end(JSON.stringify(body));
  }
}
