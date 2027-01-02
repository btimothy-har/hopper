import type { ComponentChildren } from "preact";

const WORDS = [
  "import from export const let function async await return if else elif for while in of new class def with not and or",
  "is None True False create table index alter add column select insert into update set delete where order by on values",
  "primary key references check null unique integer text fn func pub struct type interface match impl use mod",
]
  .join(" ")
  .replaceAll(" ", "|");

const PIECES = new RegExp(
  `("""[^"]*(?:"""|$)|/\\*\\*.*|//.*|--\\s.*|#\\s.*)|("[^"]*"|'[^']*')|\\b(?:${WORDS})\\b`,
  "g",
);

/** Enough colour to read by, whatever the language: comments, texts and the usual words. */
export function coloured(line: string): ComponentChildren {
  const text = line.replace(/\t/g, "    ");
  if (!text) return " ";
  const parts: ComponentChildren[] = [];
  let from = 0;
  for (const found of text.matchAll(PIECES)) {
    const look = found[1] ? "comment" : found[2] ? "text" : "word";
    parts.push(text.slice(from, found.index), <span class={`code-${look}`}>{found[0]}</span>);
    from = found.index + found[0].length;
  }
  return [...parts, text.slice(from)];
}
