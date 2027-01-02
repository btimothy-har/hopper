import type { Note, OutAct, OutText, Version } from "../../src/outbox";
import type { Comment, Person } from "../../src/wire";
import { type Call, Refused } from "../browser/stand-in";
import type { Workspace } from "../browser/workspace";
import { contexts, fileTickets, type Tickets } from "./outbox-context";
import {
  MAIL,
  NOTE_AGAIN,
  NOTES_BEFORE,
  NOTES_NOW,
  REPLY,
  REPLY_AGAIN,
  REVIEW,
  REVIEW_NOTES,
} from "./outbox-texts";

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
const PLAYED = "I am only played here, so I changed nothing. A real agent would.";

const ago = (minutes: number) => Date.now() - minutes * MINUTE;
const first = (text: string, at: number, notes: Note[] = []): Version => ({
  text,
  notes,
  by: "agent",
  at,
});

function said(number: number, author: Person, text: string, label: string, at: number): Comment {
  return {
    number,
    author,
    text,
    label,
    at,
    sent_at: at,
    place: { on: "thing", stop: 1, thing: 1, version: 1, at: null },
  };
}
const answer = (number: number, to: number, author: Person, text: string, at: number): Comment => ({
  ...said(number, author, text, "", at),
  place: { on: "comment", number: to },
});

const HERON = operator(3, "heron");
const KESTREL = operator(2, "kestrel");
const YOU: Person = { kind: "human" };

function texts(tickets: Tickets): OutText[] {
  const context = contexts(tickets);
  return [
    {
      id: 1,
      ...context.reply,
      worksite: SHOP,
      ticket: tickets.islands,
      author: HERON,
      title: "Reply to Mika Sund",
      where: "GitHub, issue 57",
      readers: "Anybody can read it",
      link: { name: "Open", href: "https://github.com/example/tea-shop/issues/57" },
      why: "it turns somebody down",
      verdict: null,
      subject: null,
      looks: "markdown",
      command: "gh issue comment 57 --repo example/tea-shop --body-file -",
      state: { is: "waiting" },
      versions: [first(REPLY, ago(4))],
      comments: [],
    },
    {
      id: 2,
      ...context.review,
      worksite: SHOP,
      ticket: tickets.review,
      author: KESTREL,
      title: "Review for Tomas Reed",
      where: "GitHub, pull request 63",
      readers: "Anybody can read it",
      link: { name: "Open", href: "https://github.com/example/tea-shop/pull/63" },
      why: "it disagrees with somebody",
      verdict: "Asks for changes",
      subject: null,
      looks: "markdown",
      command: "gh api repos/example/tea-shop/pulls/63/reviews --method POST --input -",
      state: { is: "waiting" },
      versions: [first(REVIEW, ago(22), REVIEW_NOTES)],
      comments: [],
    },
    {
      id: 3,
      ...context.release,
      worksite: SHOP,
      ticket: tickets.release,
      author: FOREMAN,
      title: "Release notes for 2.4",
      where: "GitHub, release 2.4",
      readers: "Public, and 212 people get a mail",
      link: { name: "Open", href: "https://github.com/example/tea-shop/releases" },
      why: "you asked to see release notes first",
      verdict: null,
      subject: null,
      looks: "markdown",
      command: "gh release create v2.4 --repo example/tea-shop --title 2.4 --notes-file -",
      state: { is: "waiting" },
      versions: [first(NOTES_BEFORE, ago(75)), first(NOTES_NOW, ago(9))],
      comments: [
        said(
          1,
          YOU,
          "Nobody knows what a guest basket is.",
          "“Guest baskets are merged into…”",
          ago(40),
        ),
        said(
          2,
          YOU,
          "Is this true on old phones too? Then say so.",
          "“Photos are a tenth of…”",
          ago(40),
        ),
        answer(3, 1, FOREMAN, "It now says what people see: the basket stays.", ago(9)),
        answer(4, 2, FOREMAN, "Yes, I tried it on two. Added.", ago(9)),
      ],
    },
    {
      id: 4,
      ...context.mail,
      worksite: NOTES,
      ticket: tickets.printing,
      author: FOREMAN,
      title: "Mail to Hillside Print",
      where: "To orders@hillside.example",
      readers: "Only they read it",
      link: null,
      why: "it promises a date",
      verdict: null,
      subject: "200 spring notebooks, and a new address for invoices",
      looks: "plain",
      command:
        'send-mail --from notes@example.com --to orders@hillside.example --subject "200 spring notebooks, and a new address for invoices"',
      state: { is: "waiting" },
      versions: [first(MAIL, ago(51))],
      comments: [],
    },
    {
      id: 5,
      ...context.photos,
      worksite: SHOP,
      ticket: 7,
      author: KESTREL,
      title: "Reply to Ana Brook",
      where: "GitHub, issue 49",
      readers: "Anybody can read it",
      link: { name: "Open", href: "https://github.com/example/tea-shop/issues/49" },
      why: "it promises something",
      verdict: null,
      subject: null,
      looks: "markdown",
      command: "gh issue comment 49 --repo example/tea-shop --body-file -",
      state: {
        is: "sent",
        at: ago(130),
        place: "GitHub",
        link: "https://github.com/example/tea-shop/issues/49#issuecomment-1",
      },
      versions: [
        first(
          "Photos are a tenth of their size since this morning. Tell us if yours still take long.",
          ago(150),
        ),
      ],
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
    /** What the person changes is one version, however often they do. */
    const change = (changed: Partial<Version>) => {
      if (version.by === "you") Object.assign(version, changed, { at: now });
      else {
        one.versions.push({ ...version, ...changed, by: "you", at: now });
        // What was not sent yet is about the text that will be sent back.
        for (const { place, sent_at } of one.comments) {
          if (sent_at === null && place.on === "thing") place.version = one.versions.length;
        }
      }
      one.state = { is: "waiting" };
    };
    switch (act.do) {
      case "approve":
        one.state = { is: "leaving", at: now + LEAVES_IN };
        break;
      case "drop":
        one.state = { is: "dropped", at: now, why: act.why };
        break;
      case "edit":
        change(
          act.note === null
            ? { text: act.text }
            : {
                notes: version.notes.map((note) =>
                  note.id === act.note ? { ...note, text: act.text } : note,
                ),
              },
        );
        break;
      case "leave_out":
        change({ notes: version.notes.filter(({ id }) => id !== act.note) });
        break;
      case "comment":
        one.comments.push({
          number: (one.comments.at(-1)?.number ?? 0) + 1,
          author: YOU,
          place: act.place,
          label: act.label,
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
    if (one.subject && !this.hasFailed) {
      this.hasFailed = true;
      one.state = {
        is: "failed",
        at,
        said: "send-mail: mail.example.com did not let notes@example.com in: the password is too old",
      };
      return;
    }
    const link = one.link && `${one.link.href}#sent`;
    one.state = { is: "sent", at, link, place: one.subject ? "mail" : "GitHub" };
  }

  private rewrite(one: OutText, at: number): void {
    const version = one.versions.at(-1) as Version;
    const answered = new Set(
      one.comments.flatMap(({ place }) => (place.on === "comment" ? [place.number] : [])),
    );
    const open = one.comments.filter((comment) => {
      return comment.place.on !== "comment" && !answered.has(comment.number);
    });
    const isReply = one.id === 1 && version.text !== REPLY_AGAIN;
    const noted = new Set(
      open.flatMap(({ place }) =>
        place.on === "thing" && place.at?.first.words.startsWith("n-")
          ? [place.at.first.words.slice(2)]
          : [],
      ),
    );
    if (isReply) one.versions.push(first(REPLY_AGAIN, at));
    else if (noted.has("d")) {
      const notes = version.notes.map((note) =>
        noted.has(note.id) && note.id === "d" ? { ...note, text: NOTE_AGAIN } : note,
      );
      one.versions.push(first(version.text, at, notes));
    } else one.versions.push(first(version.text, at, version.notes));
    for (const comment of open) {
      const number = (one.comments.at(-1)?.number ?? 0) + 1;
      const words = isReply || noted.has("d") ? "Done. See whether it is what you meant." : PLAYED;
      one.comments.push(answer(number, comment.number, one.author, words, at));
    }
    one.state = { is: "waiting" };
  }
}
