import { lexer, type Tokens } from "marked";
import type { About, Subject } from "./walkthrough/comments";
import type { TextVersion } from "./wire";

/** A paragraph, a heading, a point of a list or another block of a text: what can be commented on. */
export interface Part {
  key: string;
  /** Its own Markdown. */
  text: string;
  /** What to draw it from. An address that links name only by a word may stand elsewhere in the text. */
  drawn: string;
  isPoint: boolean;
  /** Its lines in the whole text, from 1. */
  first: number;
  last: number;
}

const breaksIn = (text: string) => text.split("\n").length - 1;

export function partsOf(text: string): Part[] {
  const parts: Omit<Part, "drawn">[] = [];
  const addresses: string[] = [];
  let line = 1;
  /** Takes what stands at the line that is next, and goes on behind it. */
  const take = (raw: string, isPoint: boolean) => {
    const own = raw.replace(/^(?:[ \t]*\n)+/, "");
    const first = line + breaksIn(raw) - breaksIn(own);
    const words = own.trimEnd();
    if (words) {
      parts.push({ key: `l${first}`, text: words, isPoint, first, last: first + breaksIn(words) });
    }
    line += breaksIn(raw);
  };
  for (const token of lexer(text, { gfm: true, breaks: true })) {
    if (token.type === "def") addresses.push(token.raw.trim());
    if (token.type === "space" || token.type === "def") {
      line += breaksIn(token.raw);
    } else if (token.type === "list") {
      const after = line + breaksIn(token.raw);
      for (const { raw } of (token as Tokens.List).items) take(raw, true);
      line = after;
    } else take(token.raw, false);
  }
  const all = addresses.join("\n");
  return parts.map((part) => ({ ...part, drawn: all ? `${part.text}\n\n${all}` : part.text }));
}

export const remarkKey = (number: number) => `r${number}`;

/** The places of a version: the parts of its text, and its remarks. */
export function versionSubject({ number, content }: TextVersion, parts: Part[]): Subject {
  const remarks = content.remarks.map(({ text }, index) => ({
    key: remarkKey(index + 1),
    text,
    number: index + 1,
  }));
  const places = [...parts.map(({ key, text }) => ({ key, text })), ...remarks];
  const has = (about: About) =>
    (about.on === "text" || about.on === "remark") && about.version === number;
  const aboutOf = (key: string | undefined): About => {
    const part = parts.find((one) => one.key === key);
    if (part) return { on: "text", version: number, first: part.first, last: part.last };
    return { on: "remark", version: number, number: Number(key?.slice(1) ?? 1) };
  };
  return {
    slot: "text",
    name: content.title,
    whole: aboutOf(places[0]?.key),
    places,
    list: "part",
    from: ({ key }) => aboutOf(key),
    ends: (about) => {
      if (!has(about)) return null;
      let keys: (string | undefined)[] = [];
      if (about.on === "remark") keys = [remarkKey(about.number)];
      if (about.on === "text") {
        // An agent or another browser may have chosen other lines than these parts have.
        keys = parts
          .filter(({ first, last }) => first <= about.last && last >= about.first)
          .map(({ key }) => key);
      }
      const first = places.find(({ key }) => key === keys[0]);
      const last = places.find(({ key }) => key === keys.at(-1));
      return first && last ? [first, last] : null;
    },
    has,
  };
}
