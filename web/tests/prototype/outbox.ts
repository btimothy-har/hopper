import type { OutAct, OutText, Version } from "../../src/outbox";
import type { Person } from "../../src/wire";
import { type Call, Refused } from "../browser/stand-in";
import type { Workspace } from "../browser/workspace";
import {
  besides,
  MAIL,
  NOTES_BEFORE,
  NOTES_NOW,
  PHOTOS,
  REPLY,
  REPLY_AGAIN,
  REVIEW,
  REVIEW_AGAIN,
} from "./outbox-texts";
import { fileTickets, type Tickets } from "./outbox-tickets";

// Plays the outbox. Nothing is sent anywhere, and the agents answer with what is written here.

const SHOP = "/work/tea-shop";
const NOTES = "/work/field-notes";
const MINUTE = 60_000;
/** How long an approved text can still be stopped. */
const LEAVES_IN = 5000;
const SENDING = 1200;
const REWRITING = 6000;

const operator = (n: number, name: string): Person => ({
  kind: "operator",
  agent_id: `ag_${n}`,
  floor_id: "fl_1",
  job: { id: `jb_${n}`, name },
});
const FOREMAN: Person = { kind: "foreman", agent_id: "ag_1", floor_id: "fl_1" };
/** What comes back after a comment. The others come back as they were: they are only played. */
const AGAIN = new Map([
  [1, REPLY_AGAIN],
  [2, REVIEW_AGAIN],
]);

const ago = (minutes: number) => Date.now() - minutes * MINUTE;
const first = (text: string, at: number): Version => ({ text, by: "agent", at });

const HERON = operator(3, "heron");
const KESTREL = operator(2, "kestrel");
const YOU: Person = { kind: "human" };

function texts(tickets: Tickets): OutText[] {
  const { reply, review, release, mail, photos } = besides(tickets);
  const waiting = { worksite: SHOP, state: { is: "waiting" } } as const;
  return [
    {
      ...waiting,
      ...reply,
      id: 1,
      author: HERON,
      title: "Reply to Mika Sund",
      audience: "Public",
      command: "gh issue comment 57 --repo example/tea-shop --body-file -",
      versions: [first(REPLY, ago(4))],
      comments: [],
    },
    {
      ...waiting,
      ...review,
      id: 2,
      author: KESTREL,
      title: "Review for Tomas Reed",
      audience: "Public",
      command: "gh pr review 63 --repo example/tea-shop --request-changes --body-file -",
      versions: [first(REVIEW, ago(22))],
      comments: [],
    },
    {
      ...waiting,
      ...release,
      id: 3,
      author: FOREMAN,
      title: "Release notes for 2.4",
      audience: "Public",
      command: "gh release create v2.4 --repo example/tea-shop --title 2.4 --notes-file -",
      versions: [first(NOTES_BEFORE, ago(75)), first(NOTES_NOW, ago(9))],
      comments: [],
    },
    {
      ...waiting,
      ...mail,
      id: 4,
      worksite: NOTES,
      author: FOREMAN,
      title: "Order for 200 notebooks",
      audience: "Hillside Print",
      command: "send-mail --from notes@example.com --to orders@hillside.example",
      versions: [first(MAIL, ago(51))],
      comments: [],
    },
    {
      ...waiting,
      ...photos,
      id: 5,
      author: KESTREL,
      title: "Reply to Ana Brook",
      audience: "Public",
      command: "gh issue comment 49 --repo example/tea-shop --body-file -",
      state: {
        is: "sent",
        at: ago(130),
        place: "GitHub",
        link: "https://github.com/example/tea-shop/issues/49#issuecomment-1",
      },
      versions: [first(PHOTOS, ago(150))],
      comments: [],
    },
  ];
}

export class Outbox {
  private all: OutText[];
  /** The mail fails the first time, so that one can see how that looks. */
  private hasFailed = false;

  private readonly tickets: Tickets;

  constructor(
    workspace: Workspace,
    private readonly tell: () => void,
  ) {
    this.tickets = fileTickets(
      workspace,
      { shop: SHOP, notes: NOTES },
      { foreman: FOREMAN, heron: HERON, kestrel: KESTREL },
    );
    this.all = texts(this.tickets);
    setInterval(() => this.step(), 250);
  }

  route({ method, path, body }: Call): { answer: unknown } | null {
    const [, rest] = /^\/api\/v1\/outbox(\/\d+|\/again)?$/.exec(path) ?? [];
    if (!path.startsWith("/api/v1/outbox")) return null;
    if (method === "POST" && rest === "/again") {
      this.all = texts(this.tickets);
      this.hasFailed = false;
      this.tell();
    } else if (method === "POST") {
      const one = this.all.find(({ id }) => `/${id}` === rest);
      if (!one) throw new Refused("not_found", "This text is not there any more.");
      this.act(one, body as OutAct);
      this.tell();
    }
    return { answer: { texts: this.all } };
  }

  private act(one: OutText, act: OutAct): void {
    const now = Date.now();
    const open = one.state.is === "waiting" || one.state.is === "failed";
    if (act.do === "stop") {
      if (one.state.is !== "leaving") throw new Refused("conflict", "Too late: it has gone out.");
      one.state = { is: "waiting" };
      return;
    }
    if (!open) throw new Refused("conflict", "This text has moved on. Look at it again.");
    const version = one.versions.at(-1) as Version;
    switch (act.do) {
      case "approve":
        one.state = { is: "leaving", at: now + LEAVES_IN };
        break;
      case "drop":
        one.state = { is: "dropped", at: now, why: act.why };
        break;
      case "edit":
        // What the person changes is one version, however often they do.
        if (version.by === "you") Object.assign(version, { text: act.text, at: now });
        else one.versions.push({ text: act.text, by: "you", at: now });
        // What was not sent yet is about the text that will be sent back.
        for (const { place } of one.comments) {
          if (place.on === "thing") place.version = one.versions.length;
        }
        one.state = { is: "waiting" };
        break;
      case "comment":
        one.comments.push({
          number: (one.comments.at(-1)?.number ?? 0) + 1,
          author: YOU,
          place: act.place,
          label: "",
          text: act.text,
          at: now,
          sent_at: null,
        });
        break;
      case "edit_comment":
        for (const comment of one.comments) {
          if (comment.number === act.number) comment.text = act.text;
        }
        break;
      case "remove_comment":
        one.comments = one.comments.filter(({ number }) => number !== act.number);
        break;
      case "send_back":
        for (const comment of one.comments) comment.sent_at ??= now;
        one.state = { is: "back", at: now };
        break;
    }
  }

  private step(): void {
    const now = Date.now();
    for (const one of this.all) {
      const { state } = one;
      if (state.is === "leaving" && now > state.at) one.state = { is: "sending" };
      else if (state.is === "sending") {
        // Its time is kept by the steps: it is only played.
        if (Math.random() > 250 / SENDING) continue;
        this.send(one, now);
      } else if (state.is === "back" && now - state.at > REWRITING) this.rewrite(one, now);
      else continue;
      this.tell();
    }
  }

  private send(one: OutText, at: number): void {
    if (one.id === 4 && !this.hasFailed) {
      this.hasFailed = true;
      one.state = {
        is: "failed",
        at,
        said: "send-mail: mail.example.com did not let notes@example.com in: the password is too old",
      };
      return;
    }
    one.state =
      one.id === 4
        ? { is: "sent", at, link: null, place: "mail" }
        : { is: "sent", at, link: "https://github.com/example/tea-shop#sent", place: "GitHub" };
  }

  private rewrite(one: OutText, at: number): void {
    one.versions.push(first(AGAIN.get(one.id) ?? (one.versions.at(-1) as Version).text, at));
    one.comments = [];
    one.state = { is: "waiting" };
  }
}
