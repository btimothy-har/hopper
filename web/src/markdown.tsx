import { lexer, type Token, type Tokens } from "marked";
import type { ComponentChildren, JSX } from "preact";
import { useMemo } from "preact/hooks";
import { hrefTo } from "./route";
import type { WorksiteKey } from "./wire";

// What agents write is shown to the person who is signed in, so it must never become markup. `marked` only splits the
// text into tokens. Each token becomes an element below, and whatever has no element here is shown as the text it is.

const MAX_DEPTH = 24;
const SAFE_PROTOCOLS = new Set(["http:", "https:", "mailto:"]);

/** The address when it is a full one that is safe to open, or `null`. */
export function safeHref(raw: string): string | null {
  try {
    const url = new URL(raw);
    return SAFE_PROTOCOLS.has(url.protocol) ? url.href : null;
  } catch {
    // A path would open inside Hopper, where it means nothing.
    return null;
  }
}

const NAMED: Record<string, string> = {
  amp: "&",
  lt: "<",
  gt: ">",
  quot: '"',
  apos: "'",
  nbsp: "\u00a0",
};

function decodeEntities(text: string): string {
  return text.replace(
    /&(?:#(\d{1,7})|#[xX]([\da-fA-F]{1,6})|([a-z]{2,4}));/g,
    (all, dec, hex, name) => {
      if (name) return NAMED[name] ?? all;
      const code = dec ? Number(dec) : Number.parseInt(hex, 16);
      return code > 0 && code <= 0x10ffff ? String.fromCodePoint(code) : all;
    },
  );
}

function Anchor({
  href,
  children,
}: {
  href: string;
  /** What its source says beside its words: the address, and the name that it has elsewhere in the text. */
  source?: string;
  children: ComponentChildren;
}) {
  return (
    <a href={href} title={href} target="_blank" rel="noopener noreferrer">
      {children}
    </a>
  );
}

/** Where a link leads, behind its words. */
const Address = ({ href }: { href: string }) => <span class="link-address"> ({href})</span>;

/**
 * Where a text stands: how deep in other elements, and in which worksite, so that `#12` can lead to its ticket, `W12`
 * to its walkthrough and `O12` to its text in the outbox.
 */
interface At {
  depth: number;
  worksite: WorksiteKey | null;
  inLink?: boolean;
  /** Draws a letter in brackets, such as `(A)`, or leaves it as it is with nothing. */
  letter?: DrawLetter | undefined;
  /** Links have their addresses behind them. */
  hasAddresses?: boolean;
  /** All that the source says has to be seen. */
  isWhole?: boolean;
}

const VIEWS: Record<string, "ticket" | "walkthrough" | "outbox"> = {
  "#": "ticket",
  W: "walkthrough",
  O: "outbox",
};

type DrawLetter = (letter: string) => ComponentChildren;

function renderAll(tokens: Token[] | undefined, at: At): ComponentChildren[] {
  return (tokens ?? []).map((token) => renderToken(token, { ...at, depth: at.depth + 1 }));
}

function renderWords(text: string, { letter, ...at }: At): ComponentChildren {
  const { worksite, inLink } = at;
  if (letter && !inLink) {
    // Every second part is the letter that the group in the pattern caught.
    return text
      .split(/\(([A-Z])\)/)
      .map((part, index) =>
        index % 2 === 0 ? renderWords(part, at) : (letter(part) ?? `(${part})`),
      );
  }
  const words = decodeEntities(text);
  if (!worksite || inLink) return words;
  // Every second part is what the group in the pattern caught.
  return words.split(/(?<![\w&/#])([#WO][1-9]\d{0,8})\b/).map((part, index) => {
    const view = index % 2 === 1 && VIEWS[part.charAt(0)];
    if (!view) return part;
    return <a href={hrefTo({ view, worksite, number: Number(part.slice(1)) })}>{part}</a>;
  });
}

function renderToken(token: Token, at: At): ComponentChildren {
  if (at.depth > MAX_DEPTH) return token.raw;
  switch (token.type) {
    case "space":
    case "def":
      return null;
    case "paragraph":
      return <p>{renderAll(token.tokens, at)}</p>;
    case "text":
      return token.tokens ? renderAll(token.tokens, at) : renderWords(token.text, at);
    case "escape":
      return token.text;
    case "strong":
      return <strong>{renderAll(token.tokens, at)}</strong>;
    case "em":
      return <em>{renderAll(token.tokens, at)}</em>;
    case "del":
      return <del>{renderAll(token.tokens, at)}</del>;
    case "codespan":
      return <code>{token.text}</code>;
    case "br":
      return <br />;
    case "hr":
      return <hr />;
    case "heading": {
      // The page has its own headings, so the ones in a text start below them.
      const Heading = `h${Math.min(token.depth + 2, 6)}` as "h3";
      return <Heading>{renderAll(token.tokens, at)}</Heading>;
    }
    case "code":
      return (
        <pre>
          {at.isWhole && token.lang && <span class="code-lang">{token.lang}</span>}
          <code>{token.text}</code>
        </pre>
      );
    case "blockquote":
      return <blockquote>{renderAll(token.tokens, at)}</blockquote>;
    case "list":
      return renderList(token as Tokens.List, at);
    case "checkbox":
      return <input type="checkbox" checked={token.checked} disabled />;
    case "table":
      return renderTable(token as Tokens.Table, at);
    case "link": {
      const href = safeHref(decodeEntities(token.href));
      if (!href) return token.raw;
      const words = renderAll(token.tokens, { ...at, inLink: true });
      return (
        <>
          <Anchor href={href} source={besideWords(token as Tokens.Link)}>
            {words}
          </Anchor>
          {at.hasAddresses && !isAddress(token as Tokens.Link, href) && <Address href={href} />}
        </>
      );
    }
    case "image": {
      if (at.isWhole) return token.raw;
      // Loading a picture would tell its server that somebody is reading this.
      const href = safeHref(decodeEntities(token.href));
      return href ? <Anchor href={href}>{token.text || href}</Anchor> : token.raw;
    }
    default:
      return token.raw;
  }
}

/** Whether the words of a link are the very address that it leads to. */
const isAddress = ({ raw, text, href }: Tokens.Link, full: string) =>
  !raw.startsWith("[") || text === href || text === full;

/** An address that stands there by itself has nothing beside it, and one that is named by a word stands elsewhere. */
function besideWords({ raw, href }: Tokens.Link): string {
  if (!raw.startsWith("[")) return "";
  return raw.endsWith(")") ? href : (/\]\[([^[\]]*)\]$/.exec(raw)?.[1] ?? "");
}

/** A point of a list. Its readers see a number that is counted anew. */
const Point = ({
  isTask,
  children,
}: {
  isTask: boolean;
  /** The number that it has in the source. */
  source: string;
  children: ComponentChildren;
}) => <li class={isTask ? "task" : undefined}>{children}</li>;

function renderList(list: Tokens.List, at: At): JSX.Element {
  const items = list.items.map((item, index) => (
    <Point key={index} isTask={item.task} source={/^\s*(\d+)[.)]/.exec(item.raw)?.[1] ?? ""}>
      {renderAll(item.tokens, at)}
    </Point>
  ));
  return list.ordered ? (
    <ol start={list.start === "" ? 1 : list.start}>{items}</ol>
  ) : (
    <ul>{items}</ul>
  );
}

function renderTable(table: Tokens.Table, at: At): JSX.Element {
  const cell = (Cell: "th" | "td") => (content: Tokens.TableCell, index: number) => (
    <Cell key={index} style={content.align ? { textAlign: content.align } : undefined}>
      {renderAll(content.tokens, at)}
    </Cell>
  );
  return (
    <div class="table-scroll">
      <table>
        <thead>
          <tr>{table.header.map(cell("th"))}</tr>
        </thead>
        <tbody>
          {table.rows.map((row, index) => (
            <tr key={index}>{row.map(cell("td"))}</tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

/** What can be read of something that is drawn, with what its source says of it beside that, in the order of the source. */
function wordsOf(drawn: ComponentChildren): string {
  if (typeof drawn === "string" || typeof drawn === "number") return `${drawn}`;
  if (Array.isArray(drawn)) return drawn.map(wordsOf).join("");
  if (!drawn || typeof drawn !== "object" || !("props" in drawn)) return "";
  const props = drawn.props as { children?: ComponentChildren; source?: string; checked?: boolean };
  if (drawn.type === "input") return props.checked ? "x" : "";
  const words = wordsOf(props.children);
  if (drawn.type === Point) return `${props.source} ${words}`;
  return drawn.type === Anchor ? `${words} ${props.source ?? ""}` : words;
}

/** Letters, numbers and pictures: what says something. Marks alone say how it looks. */
const lettersIn = (text: string) =>
  (text.toLowerCase().match(/[\p{L}\p{N}\p{Extended_Pictographic}]/gu) ?? []).join("");

/** Whether what is drawn says all that its source says, and nothing else that could hide what is missing. */
const isAllDrawn = (source: string, drawn: ComponentChildren) =>
  lettersIn(decodeEntities(source)) === lettersIn(decodeEntities(wordsOf(drawn)));

function renderText(
  text: string,
  at: Omit<At, "depth">,
  from: number | undefined,
): ComponentChildren {
  try {
    const tokens = lexer(text, { gfm: true, breaks: true });
    for (const token of tokens) {
      if (from !== undefined && token.type === "list" && token.ordered) token.start = from;
    }
    return renderAll(tokens, { depth: 0, ...at });
  } catch {
    // Nested too deeply to take apart. The words still matter more than their look.
    return <p class="plain">{text}</p>;
  }
}

/** Markdown with its marks. */
export const AsWritten = ({ text }: { text: string }) => <p class="as-written">{text}</p>;

export function Markdown({
  text,
  worksite = null,
  letter,
  from,
  whole,
  hasAddresses = whole !== undefined,
}: {
  text: string;
  worksite?: WorksiteKey | null;
  letter?: DrawLetter;
  /** The number that its list begins with, where it is a piece of a longer one. */
  from?: number | undefined;
  /**
   * The Markdown of which nothing may stay out of sight, for somebody who answers for it. What would not be drawn, such
   * as the title of a link, has all of it shown as it is written.
   */
  whole?: string;
  /** Shows where each link leads, for somebody who cannot know who wrote it. */
  hasAddresses?: boolean;
}) {
  const content = useMemo(() => {
    const isWhole = whole !== undefined;
    const drawn = renderText(text, { worksite, letter, isWhole, hasAddresses }, from);
    return isWhole && !isAllDrawn(whole, drawn) ? <AsWritten text={whole} /> : drawn;
  }, [text, worksite, letter, from, whole, hasAddresses]);
  return <div class="markdown">{content}</div>;
}
