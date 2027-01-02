import { lexer } from "marked";
import { cache, send } from "./data";
import type { Query } from "./data/api";
import type { Comment, Person, Place, WorksiteKey } from "./wire";

// A mock-up: texts that agents want to send in the person's name. `tests/prototype/outbox.ts` plays the server.

/** What is said at some lines of a file. */
export interface Remark {
  id: string;
  path: string;
  /** The number of the first line in `code`. */
  from: number;
  /** One to three lines, as `git diff` has them. */
  code: string[];
  /** What somebody wrote there, where this answers it. */
  answers: { who: string; text: string } | null;
  text: string;
}

export interface Version {
  /** May be empty where there are remarks. */
  text: string;
  remarks: Remark[];
  by: "agent" | "you";
  at: number;
}

export type OutState =
  | { is: "waiting" }
  /** Approved. It can still be stopped until then. */
  | { is: "leaving"; at: number }
  | { is: "sending" }
  | { is: "sent"; at: number; link: string | null; place: string }
  | { is: "failed"; at: number; said: string }
  | { is: "back"; at: number }
  | { is: "dropped"; at: number; why: string };

export interface OutText {
  id: number;
  worksite: WorksiteKey;
  author: Person;
  /** What it is and for whom, such as "Reply to Mika". */
  title: string;
  /** The person it is for, or else the place where it goes. */
  to: string;
  /** What the person has to know to judge it, as Markdown. Its first sentence says what the text is for. */
  context: string;
  /** What backs the text, in a few lines with links. The agent leaves it out where there is nothing to say. */
  evidence: string | null;
  command: string;
  state: OutState;
  /** The last one is what would be sent. */
  versions: Version[];
  /** On the last version. */
  comments: Comment[];
}

export type OutAct =
  | { do: "approve" }
  | { do: "stop" }
  | { do: "drop"; why: string }
  /** The words of each remark by its id. One without words is left out. */
  | { do: "edit"; text: string; remarks: Record<string, string> }
  | { do: "comment"; place: Place; text: string }
  | { do: "edit_comment"; number: number; text: string }
  | { do: "remove_comment"; number: number }
  | { do: "send_back" };

const PATH = "/api/v1/outbox";
export const outbox: Query<{ texts: OutText[] }> = {
  path: PATH,
  touchedBy: (change) => (change.type as string) === "outbox_changed",
};

export async function act(id: number, what: OutAct): Promise<void> {
  cache.put(outbox, await send<{ texts: OutText[] }>("POST", `${PATH}/${id}`, what));
}

/** Whether it is the person's turn. */
export const isWaiting = ({ state }: OutText) => state.is === "waiting" || state.is === "failed";
export const isOver = ({ state }: OutText) => state.is === "sent" || state.is === "dropped";

export const newest = ({ versions }: OutText): Version => versions.at(-1) as Version;
/** The first sentence of the context, without its links. */
export const purpose = ({ context }: OutText) => {
  const words = context.replace(/\[([^\]]+)\]\([^)]+\)/g, "$1");
  return /^.*?[.!?](?=\s|$)/.exec(words)?.[0] ?? words;
};
export const unsent = ({ comments }: OutText) => comments.filter((one) => one.sent_at === null);

/** What is said at the end of a published text, which Hopper knows and no agent has to. */
export const lastLine = (one: OutText) =>
  newest(one).by === "you"
    ? "[posted by an AI agent, after human edits]"
    : "[posted by an AI agent, after human review]";

/** A paragraph, a heading or one point of a list: what can be commented on. */
export interface Part {
  key: string;
  text: string;
  isPoint: boolean;
}

export const partsOf = (text: string): Part[] =>
  lexer(text, { gfm: true })
    .flatMap((token) => {
      if (token.type === "space") return [];
      if (token.type !== "list") return [{ text: token.raw.trim(), isPoint: false }];
      const items = token.items as { raw: string }[];
      return items.map(({ raw }) => ({ text: raw.trimEnd(), isPoint: true }));
    })
    .map((one, index) => ({ ...one, key: `p${index + 1}` }));

/** Pairs what is alike in two lists, in their order. */
function alike<T>(a: T[], b: T[], same: (x: T, y: T) => boolean): [number, number][] {
  const size = Array.from({ length: a.length + 1 }, () => new Array<number>(b.length + 1).fill(0));
  const at = (i: number, j: number) => size[i]?.[j] ?? 0;
  for (let i = a.length - 1; i >= 0; i--) {
    for (let j = b.length - 1; j >= 0; j--) {
      const row = size[i] as number[];
      row[j] = same(a[i] as T, b[j] as T)
        ? at(i + 1, j + 1) + 1
        : Math.max(at(i + 1, j), at(i, j + 1));
    }
  }
  const pairs: [number, number][] = [];
  for (let i = 0, j = 0; i < a.length && j < b.length; ) {
    if (same(a[i] as T, b[j] as T)) pairs.push([i++, j++]);
    else if (at(i + 1, j) >= at(i, j + 1)) i++;
    else j++;
  }
  return pairs;
}

export type Piece = { is: "same" | "new" | "gone"; text: string };

const plain = (text: string) => text.replace(/^(#+|[-*]|\d+\.)\s+/, "").replace(/\*\*|`/g, "");

/** Which words came and went. */
export function wordsChanged(before: string, now: string): Piece[] {
  const [a, b] = [plain(before), plain(now)].map((text) => text.split(/(?<=\s)/)) as [
    string[],
    string[],
  ];
  const pieces: Piece[] = [];
  const add = (is: Piece["is"], words: string[]) => {
    if (words.length > 0) pieces.push({ is, text: words.join("") });
  };
  let [i, j] = [0, 0];
  for (const [x, y] of [...alike(a, b, (p, q) => p.trim() === q.trim()), [a.length, b.length]]) {
    add("gone", a.slice(i, x));
    add("new", b.slice(j, y));
    if ((y as number) < b.length) add("same", [b[y as number] as string]);
    [i, j] = [(x as number) + 1, (y as number) + 1];
  }
  return pieces;
}

/** For each part as it is now, what it was: `null` where it is as before. Parts that are gone hang on the next one. */
export function partsChanged(before: Part[], now: Part[]): Map<string, { was: string }> {
  const changed = new Map<string, { was: string }>();
  let [i, j] = [0, 0];
  const pairs = alike(before, now, (a, b) => a.text === b.text);
  for (const [x, y] of [...pairs, [before.length, now.length]] as [number, number][]) {
    const [old, fresh] = [before.slice(i, x), now.slice(j, y)];
    fresh.forEach((part, index) => {
      // More that went than came: the last one takes what is left.
      const was = index === fresh.length - 1 ? old.slice(index) : old.slice(index, index + 1);
      changed.set(part.key, { was: was.map(({ text }) => text).join(" ") });
    });
    [i, j] = [x + 1, y + 1];
  }
  return changed;
}
