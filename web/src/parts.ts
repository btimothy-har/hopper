import { lexer, type Token, type Tokens } from "marked";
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
  /** The address that links name by a word. Its readers do not see it, so it is shown as it is written. */
  isAddress?: true;
  /** The number that a point of a numbered list has for its readers, whatever its Markdown says. */
  count?: number | undefined;
  /** Its lines in the whole text, from 1. */
  first: number;
  last: number;
}

const breaksIn = (text: string) => text.split("\n").length - 1;

function tokensOf(text: string): Token[] {
  try {
    return lexer(text, { gfm: true, breaks: true });
  } catch {
    // Nested too deeply to take apart, so it is one part.
    return [{ type: "text", raw: text, text }];
  }
}

export function partsOf(text: string): Part[] {
  const parts: Omit<Part, "drawn">[] = [];
  const addresses: string[] = [];
  let line = 1;
  /** Takes what stands at the line that is next, and goes on behind it. */
  const take = (raw: string, isPoint: boolean, count?: number) => {
    const own = raw.replace(/^(?:[ \t]*\n)+/, "");
    const first = line + breaksIn(raw) - breaksIn(own);
    const words = own.trimEnd();
    if (words) {
      const last = first + breaksIn(words);
      parts.push({ key: `l${first}`, text: words, isPoint, count, first, last });
    }
    line += breaksIn(raw);
  };
  for (const token of tokensOf(text)) {
    if (token.type === "def") {
      addresses.push(token.raw.trim());
      take(token.raw, false);
      const address = parts.at(-1);
      if (address) address.isAddress = true;
    } else if (token.type === "space") line += breaksIn(token.raw);
    else if (token.type === "list") {
      const after = line + breaksIn(token.raw);
      const { items, ordered, start } = token as Tokens.List;
      items.forEach(({ raw }, index) => {
        take(raw, true, ordered ? Number(start || 0) + index : undefined);
      });
      line = after;
    } else take(token.raw, false);
  }
  // Nothing of it may be missing, whatever the parser made of it.
  const signs = (raw: string) => raw.replace(/\s+/g, "");
  if (signs(parts.map((part) => part.text).join("")) !== signs(text)) {
    const last = 1 + breaksIn(text.trimEnd());
    return [{ key: "l1", text, drawn: text, isPoint: false, first: 1, last }];
  }
  const all = addresses.join("\n");
  // Before it: what is open at its end, such as a block of code, would take them in.
  return parts.map((part) => ({ ...part, drawn: all ? `${all}\n\n${part.text}` : part.text }));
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
