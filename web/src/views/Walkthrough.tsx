// A mock-up, never merged. The one page that leads the person through a finished change, a plan or a colleague's pull
// request. What it shows is made up, and comes from the prototype.
import { type ComponentChildren, createContext } from "preact";
import { useContext, useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import { walkthroughs } from "../../tests/prototype/walkthroughs";
import { api, queries, useQuery } from "../data";
import { newKey } from "../drafts";
import { Markdown } from "../markdown";
import { go, hrefTo } from "../route";
import { Failure, Toggle, useSending } from "../ui/Dialog";
import { FoldIcon } from "../ui/icons";
import { usePhone } from "../ui/phone";
import { Empty, Page } from "../ui/Shell";
import {
  type CodeLine,
  type FileChange,
  fileName,
  type KeptWalk,
  type Note,
  type Place,
  placeName,
  type RowItem,
  type Show,
  samePlace,
  stopOf,
  unnamed,
  useKeptWalk,
  type Walkthrough,
} from "../walkthrough";

const KINDS = { change: "Walkthrough", plan: "Plan", pull: "Pull request" } as const;

const many = (count: number, one: string) => `${count} ${count === 1 ? one : `${one}s`}`;

interface Open {
  walk: Walkthrough;
  kept: KeptWalk;
  /** Where a note is being written. */
  writing: Place | null;
  write: (place: Place | null) => void;
  focus: string | undefined;
}

const Walking = createContext<Open | null>(null);

function useWalking(): Open {
  const open = useContext(Walking);
  if (!open) throw new Error("This belongs on the page of a walkthrough.");
  return open;
}

/** The notes that are still to go out. What an agent suggests only counts once the person picked it. */
const drafts = ({ notes }: KeptWalk) =>
  notes.filter((one) => !one.sent && (one.by === null || one.picked));

const toStop = (id: string, at: number | string, focus?: string) =>
  hrefTo({ view: "walkthrough", id, at: `${at}`, ...(focus ? { focus } : {}) });

/** What a post in a channel has under its words, to open the walkthrough. */
export function WalkthroughCard({ id }: { id: string }) {
  const walk = walkthroughs.find((one) => one.id === id);
  return walk ? <Card walk={walk} /> : null;
}

function Card({ walk }: { walk: Walkthrough }) {
  const kept = useKeptWalk(walk);
  const waiting = drafts(kept).length;
  const last = kept.seen.at(-1) ?? 1;
  const facts = [many(walk.stops.length, "stop")];
  if (walk.files.length > 0) facts.push(many(walk.files.length, "file"));
  return (
    <a class="walk-card" href={toStop(walk.id, last)}>
      <span class="walk-card-words">
        <span class="walk-card-kind">{KINDS[walk.kind]}</span>
        <strong>{walk.title}</strong>
        <span class="quiet">{facts.join(" · ")}</span>
      </span>
      {waiting > 0 && <span class="state state-claimed">{many(waiting, "note")} not sent</span>}
      {kept.went && <span class="state state-done">Go</span>}
      <span class="button strong">{kept.seen.length > 0 ? "Go on" : "Open"}</span>
    </a>
  );
}

export function WalkthroughView({ id, at, focus }: { id: string; at: string; focus?: string }) {
  const walk = walkthroughs.find((one) => one.id === id);
  if (!walk) {
    return (
      <Page title="Not found">
        <Empty title="There is no walkthrough at this address" />
      </Page>
    );
  }
  return <Walk key={id} walk={walk} at={at} focus={focus} />;
}

function Walk({ walk, at, focus }: { walk: Walkthrough; at: string; focus: string | undefined }) {
  const kept = useKeptWalk(walk);
  const [writing, write] = useState<Place | null>(null);
  const channels = useQuery(queries.conversations()).data?.conversations ?? [];
  const channel = channels.find((one) => one.kind === "channel" && one.name === walk.channel)?.id;
  const back = hrefTo({ view: "channels", conversation: channel ?? null });
  const step = Number(at);
  const waiting = drafts(kept).length;

  useLayoutEffect(() => {
    if (focus) document.getElementById(focus)?.scrollIntoView({ block: "center" });
  }, [focus]);

  const tabs: [string, string, number | null][] = [["1", "Stops", null]];
  if (walk.files.length > 0) tabs.push(["files", "All files", walk.files.length]);
  tabs.push(["notes", "Notes", waiting || null]);
  const last = `${kept.seen.at(-1) ?? 1}`;

  return (
    <Walking.Provider value={{ walk, kept, writing, write, focus }}>
      <div class="walk-page">
        <Page
          title={walk.title}
          back={back}
          scrolls={false}
          tools={
            <div class="tabs">
              {tabs.map(([to, name, count]) => {
                const open = to === "1" ? step > 0 : to === at;
                return (
                  <button
                    key={to}
                    type="button"
                    aria-pressed={open}
                    onClick={() => {
                      write(null);
                      go({ view: "walkthrough", id: walk.id, at: to === "1" ? last : to });
                    }}
                  >
                    {name}
                    {count !== null && <span class="walk-count">{count}</span>}
                  </button>
                );
              })}
            </div>
          }
        >
          {at === "files" && <Files />}
          {at === "notes" && <Notes channel={channel} back={back} />}
          {step > 0 && <Stops step={step} back={back} />}
        </Page>
      </div>
    </Walking.Provider>
  );
}

function About({ walk }: { walk: Walkthrough }) {
  const sum = (of: "added" | "removed") => walk.files.reduce((all, one) => all + one[of], 0);
  return (
    <p class="walk-about">
      <strong>{walk.by}</strong>
      <span>{walk.number}</span>
      {walk.files.length > 0 && <Size added={sum("added")} removed={sum("removed")} />}
      {walk.guide !== walk.by && <span>read by {walk.guide}</span>}
    </p>
  );
}

const Size = ({ added, removed }: { added: number; removed: number }) => (
  <span class="walk-size">
    <span class="plus">+{added}</span> <span class="minus">−{removed}</span>
  </span>
);

/** One stop at a time: the words on the left and what they speak of on the right, or under them on a phone. */
function Stops({ step, back }: { step: number; back: string }) {
  const { walk, kept, write } = useWalking();
  const { see } = kept;
  const rest = unnamed(walk);
  const count = walk.stops.length + (rest.length > 0 ? 1 : 0);
  const at = Math.min(step, count);
  const stop = walk.stops[at - 1];
  const [listing, setListing] = useState(false);
  const thing = useRef<HTMLDivElement>(null);
  const waiting = drafts(kept).length;

  // biome-ignore lint/correctness/useExhaustiveDependencies: once for each stop
  useEffect(() => {
    see(at);
    write(null);
    setListing(false);
  }, [at]);

  useEffect(() => {
    const turn = (event: KeyboardEvent) => {
      const typing = event.target instanceof Element && event.target.closest("textarea, input");
      if (typing || event.metaKey || event.ctrlKey || event.altKey) return;
      if (event.key === "ArrowRight" && at < count) location.hash = toStop(walk.id, at + 1);
      if (event.key === "ArrowLeft" && at > 1) location.hash = toStop(walk.id, at - 1);
    };
    document.addEventListener("keydown", turn);
    return () => document.removeEventListener("keydown", turn);
  }, [at, count, walk.id]);

  const show = (mark: string) => {
    const found = [...(thing.current?.querySelectorAll(`[data-mark="${mark}"]`) ?? [])];
    found[0]?.scrollIntoView({ block: "center", behavior: "smooth" });
    for (const one of found) {
      one.classList.remove("flash");
      // Reading it makes the browser start the same animation anew.
      one.getBoundingClientRect();
      one.classList.add("flash");
    }
  };

  const titles = [...walk.stops.map(({ title }) => title)];
  if (rest.length > 0) titles.push("In no stop");

  return (
    <div class={listing ? "walk listing" : "walk"}>
      <div class="walk-scroll" key={at}>
        <section class="walk-story" aria-label="Stops">
          <About walk={walk} />
          <ol>
            {titles.map((title, index) => {
              const number = index + 1;
              const open = number === at;
              const own = index < walk.stops.length;
              return (
                <li key={title} class={open ? "open" : undefined}>
                  <a
                    class="walk-title"
                    href={toStop(walk.id, number)}
                    aria-current={open ? "step" : undefined}
                    onClick={() => setListing(false)}
                  >
                    <span class={kept.seen.includes(number) ? "walk-number seen" : "walk-number"}>
                      {own ? number : "+"}
                    </span>
                    {open ? <h2>{title}</h2> : <span>{title}</span>}
                    {!own && !open && <span class="quiet">{many(rest.length, "file")}</span>}
                  </a>
                  {open && (
                    <div class="walk-words">
                      {stop?.words.map(({ mark, text }) => (
                        <div key={text} class={mark ? "walk-word marked" : "walk-word"}>
                          {mark && (
                            <button
                              type="button"
                              class="walk-mark"
                              aria-label={`Show ${mark}`}
                              onClick={() => show(mark)}
                            >
                              {mark}
                            </button>
                          )}
                          <Markdown text={text} />
                        </div>
                      ))}
                      {!stop && <p>The stops leave out {many(rest.length, "file")}.</p>}
                      {stop && <Annotated place={{ stop: stop.id }} button="Note on this stop" />}
                    </div>
                  )}
                </li>
              );
            })}
          </ol>
        </section>
        <div class="walk-thing" ref={thing}>
          {stop
            ? stop.shows.map((one, index) => <Shown key={index} show={one} stop={stop.id} />)
            : rest.map((file) => <File key={file.path} file={file} />)}
        </div>
      </div>
      <footer class="walk-foot">
        {at > 1 ? (
          <a class="button" href={toStop(walk.id, at - 1)}>
            Back
          </a>
        ) : (
          <span />
        )}
        <button
          type="button"
          class="walk-where"
          aria-expanded={listing}
          onClick={() => setListing(!listing)}
        >
          {at} of {count}
          <FoldIcon />
        </button>
        {at < count ? (
          <a class="button strong" href={toStop(walk.id, at + 1)}>
            Next
          </a>
        ) : waiting > 0 || walk.kind === "pull" ? (
          <a class="button strong" href={toStop(walk.id, "notes")}>
            Notes
          </a>
        ) : walk.kind === "plan" ? (
          <Go />
        ) : (
          <a class="button strong" href={back}>
            Done
          </a>
        )}
      </footer>
    </div>
  );
}

function Shown({ show, stop }: { show: Show; stop: string }) {
  const { walk } = useWalking();
  switch (show.kind) {
    case "file": {
      const file = walk.files.find(({ path }) => path === show.path);
      return file ? <File file={file} folded={show.folded ?? false} marks /> : null;
    }
    case "before-after":
      return <BeforeAfter {...show} />;
    case "drawing":
      return (
        <div class="walk-panels">
          {show.panels.map(({ name, drawing }, index) => (
            <figure key={index}>
              {name && <figcaption>{name}</figcaption>}
              {drawing}
            </figure>
          ))}
        </div>
      );
    case "page":
      return <OwnPage {...show} />;
    case "rows":
      return (
        <ul class={`walk-rows ${show.look}`}>
          {show.rows.map((row) => (
            <Row key={row.id} row={row} place={{ stop, row: row.id }} />
          ))}
        </ul>
      );
  }
}

/** The app's colours and controls, so that what an agent makes looks at home without knowing them. */
const dressed = (html: string, size: string) => {
  const look = getComputedStyle(document.documentElement);
  const names = ["surface", "raised", "hover", "selected", "border", "control", "text", "muted"];
  const colours = [...names, "accent"].map(
    (name) => `--${name}:${look.getPropertyValue(`--${name}`)};`,
  );
  return `<!doctype html><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy"
  content="default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'">
<style>
:root { color-scheme: light dark; ${colours.join("")}
  --good: light-dark(#1f6b35, #86d79b); --bad: light-dark(#a3243b, #ff9aa8); }
* { box-sizing: border-box; }
body { margin: 0; padding: 1em; background: var(--surface); color: var(--text);
  font: ${size}/1.45 system-ui, sans-serif; }
button { min-height: 2.75em; padding: 0 .9em; border: 1px solid var(--control); border-radius: .5em;
  background: var(--surface); color: inherit; font: inherit; font-weight: 600; cursor: pointer; }
button:hover { background: var(--hover); }
button:disabled { color: var(--muted); cursor: default; }
button[aria-pressed="true"] { background: var(--selected); }
</style>
<body>${html}
<script>
new ResizeObserver(() => parent.postMessage({ height: document.body.offsetHeight }, "*"))
  .observe(document.body);
</script>`;
};

/**
 * What an agent made for one stop. Its frame has an origin of its own, so it reaches neither the app, nor the sign-in,
 * nor the network. All that it can say is how tall it is.
 */
function OwnPage({ name, html }: { name: string; html: string }) {
  const frame = useRef<HTMLIFrameElement>(null);
  const [height, setHeight] = useState(0);
  const [page] = useState(() => dressed(html, getComputedStyle(document.body).fontSize));
  useEffect(() => {
    const hear = ({ source, data }: MessageEvent) => {
      if (source !== frame.current?.contentWindow || typeof data?.height !== "number") return;
      setHeight(Math.min(Math.max(data.height, 0), 1200));
    };
    window.addEventListener("message", hear);
    return () => window.removeEventListener("message", hear);
  }, []);
  return (
    <iframe
      ref={frame}
      class="walk-own"
      title={name}
      sandbox="allow-scripts"
      srcdoc={page}
      style={{ height: `${height}px` }}
    />
  );
}

/** Side by side where there is room. A phone has them in one place, so that what differs jumps out. */
function BeforeAfter({ before, after }: { before: ComponentChildren; after: ComponentChildren }) {
  const phone = usePhone();
  const [now, setNow] = useState(true);
  const sides: [string, ComponentChildren, boolean][] = [
    ["Before", before, false],
    ["Now", after, true],
  ];
  if (!phone) {
    return (
      <div class="walk-panels pictures">
        {sides.map(([name, picture]) => (
          <figure key={name}>
            <figcaption>{name}</figcaption>
            {picture}
          </figure>
        ))}
      </div>
    );
  }
  return (
    <div class="walk-panels pictures">
      <div class="tabs">
        {sides.map(([name, , is]) => (
          <button key={name} type="button" aria-pressed={is === now} onClick={() => setNow(is)}>
            {name}
          </button>
        ))}
      </div>
      <figure>{now ? after : before}</figure>
    </div>
  );
}

function Row({ row, place }: { row: RowItem; place: Place }) {
  return (
    <li>
      <div class="walk-row">
        <strong>{row.name}</strong>
        <span>{row.text}</span>
        {row.instead && <span class="quiet">Not: {row.instead}</span>}
      </div>
      <Annotated place={place} button="Note" />
    </li>
  );
}

/** The notes on one place, with a button that starts another. */
function Annotated({ place, button }: { place: Place; button: string }) {
  const { kept, writing, write } = useWalking();
  const here = writing !== null && samePlace(writing, place);
  return (
    <div class="walk-annotated">
      <NotesAt place={place} />
      {!here && !kept.went && (
        <button type="button" class="link" onClick={() => write(place)}>
          {button}
        </button>
      )}
    </div>
  );
}

function NotesAt({ place }: { place: Place }) {
  const { kept, writing, write } = useWalking();
  const notes = kept.notes.filter((one) => samePlace(one.place, place));
  return (
    <>
      {notes.map((note) => (
        <NoteCard key={note.id} note={note} />
      ))}
      {writing && samePlace(writing, place) && (
        <NoteEditor
          onKeep={(text) => {
            kept.add(place, text);
            write(null);
          }}
          onClose={() => write(null)}
        />
      )}
    </>
  );
}

function NoteEditor({
  text = "",
  onKeep,
  onClose,
}: {
  text?: string;
  onKeep: (text: string) => void;
  onClose: () => void;
}) {
  const field = useRef<HTMLTextAreaElement>(null);
  const [empty, setEmpty] = useState(text === "");
  useLayoutEffect(() => {
    field.current?.focus();
    field.current?.setSelectionRange(text.length, text.length);
    field.current?.closest("form")?.scrollIntoView({ block: "nearest" });
  }, [text]);
  const keep = () => {
    const written = field.current?.value.trim();
    if (written) onKeep(written);
  };
  return (
    <form
      class="walk-editor"
      onSubmit={(event) => {
        event.preventDefault();
        keep();
      }}
    >
      <textarea
        ref={field}
        aria-label="Note"
        rows={2}
        defaultValue={text}
        onInput={(event) => setEmpty(event.currentTarget.value.trim() === "")}
        onKeyDown={(event) => {
          if (event.key === "Escape") onClose();
          if (event.key === "Enter" && (event.metaKey || event.ctrlKey)) keep();
        }}
      />
      <div class="buttons">
        <button type="submit" class="button small strong" disabled={empty}>
          Keep
        </button>
        <button type="button" class="button small" onClick={onClose}>
          Cancel
        </button>
      </div>
    </form>
  );
}

function NoteCard({ note, where }: { note: Note; where?: ComponentChildren }) {
  const { walk, kept } = useWalking();
  const [editing, setEditing] = useState(false);
  const pull = walk.kind === "pull";
  return (
    <div class={note.by ? "walk-note suggested" : "walk-note"} id={`note-${note.id}`}>
      {where}
      {editing ? (
        <NoteEditor
          text={note.text}
          onKeep={(text) => {
            kept.alter(note.id, { text });
            setEditing(false);
          }}
          onClose={() => setEditing(false)}
        />
      ) : (
        <>
          {note.by && <strong class="walk-by">{note.by}</strong>}
          <Markdown text={note.text} />
          {note.sent ? (
            <span class="state state-done">{pull ? "On GitHub" : "Sent"}</span>
          ) : (
            <div class="walk-note-tools">
              {pull && (
                <Toggle on={note.picked} onChange={(picked) => kept.alter(note.id, { picked })}>
                  To GitHub
                </Toggle>
              )}
              <button type="button" class="link" onClick={() => setEditing(true)}>
                Edit
              </button>
              <button type="button" class="link" onClick={() => kept.remove(note.id)}>
                Remove
              </button>
            </div>
          )}
        </>
      )}
    </div>
  );
}

const WORDS =
  /(\/\*\*.*|\/\/.*|--\s.*)|("[^"]*")|\b(import|from|export|const|function|async|await|return|if|for|of|new|create table|create index|primary key|references|check|not null|on|integer)\b/g;

/** Enough colour to read by: comments, texts and the words of the language. */
function coloured(text: string): ComponentChildren[] {
  const parts: ComponentChildren[] = [];
  let from = 0;
  for (const found of text.matchAll(WORDS)) {
    const look = found[1] ? "comment" : found[2] ? "text" : "word";
    parts.push(text.slice(from, found.index), <span class={`code-${look}`}>{found[0]}</span>);
    from = found.index + found[0].length;
  }
  return [...parts, text.slice(from)];
}

function File({
  file,
  folded = false,
  marks = false,
  stop,
}: {
  file: FileChange;
  folded?: boolean;
  /** Whether the lines carry the letters of the stop's words. */
  marks?: boolean;
  /** Says which stop shows it. */
  stop?: ComponentChildren;
}) {
  const { kept, writing, write, focus } = useWalking();
  const noted = kept.notes.some(({ place }) => place.file === file.path);
  const [open, setOpen] = useState(!folded || noted);
  const name = fileName(file.path);
  const place = { file: file.path };
  return (
    <section
      class={open ? "walk-file open" : "walk-file"}
      id={`file-${file.path}`}
      aria-label={file.path}
    >
      <header>
        <button type="button" class="walk-fold" aria-expanded={open} onClick={() => setOpen(!open)}>
          <FoldIcon />
          <span class="walk-path">
            <span class="quiet">{file.path.slice(0, -name.length)}</span>
            <strong>{name}</strong>
          </span>
          {file.kind !== "Changed" && <span class="state state-ready">{file.kind}</span>}
          <Size added={file.added} removed={file.removed} />
        </button>
        {stop}
        {!kept.went && (
          <button
            type="button"
            class="button small"
            aria-label={`Note on ${name}`}
            onClick={() => {
              setOpen(true);
              write(place);
            }}
          >
            Note
          </button>
        )}
      </header>
      {open && (
        <>
          <NotesAt place={place} />
          <div class="walk-code">
            {file.hunks.map(({ lines }, index) => (
              <div key={lines[0]?.key} class={index > 0 ? "walk-hunk gap" : "walk-hunk"}>
                {lines.map((line, at) => (
                  <Line
                    key={line.key}
                    line={line}
                    file={file.path}
                    mark={marks ? line.mark : undefined}
                    first={lines[at - 1]?.mark !== line.mark}
                    writing={writing?.file === file.path && writing.line === line.key}
                    focused={focus === `line-${file.path}-${line.key}`}
                  />
                ))}
              </div>
            ))}
          </div>
        </>
      )}
    </section>
  );
}

/** What does not fit goes on under its own line, a little further in. */
const hanging = (text: string) => {
  const indent = text.length - text.trimStart().length + 2;
  return { paddingLeft: `${indent}ch`, textIndent: `-${indent}ch` };
};

const LOOKS = { "+": "added", "-": "removed", " ": "same" } as const;

function Line({
  line,
  file,
  mark,
  first,
  writing,
  focused,
}: {
  line: CodeLine;
  file: string;
  mark: string | undefined;
  first: boolean;
  writing: boolean;
  focused: boolean;
}) {
  const { kept, write } = useWalking();
  const place = { file, line: line.key };
  const looks = ["walk-line", LOOKS[line.sign]];
  if (mark) looks.push("marked");
  if (writing || focused) looks.push("chosen");
  return (
    <>
      {/* biome-ignore lint/a11y/noStaticElementInteractions: the button in it does the same */}
      {/* biome-ignore lint/a11y/useKeyWithClickEvents: the button in it does the same */}
      <div
        class={looks.join(" ")}
        data-mark={mark}
        onClick={() => {
          // Choosing text to copy ends in a click too.
          if (getSelection()?.isCollapsed === false || kept.went) return;
          write(place);
        }}
      >
        <button type="button" class="walk-line-number" aria-label={`Note on line ${line.number}`}>
          {line.number}
        </button>
        <span class="walk-sign">{line.sign}</span>
        <code style={hanging(line.text)}>{coloured(line.text)}</code>
        {mark && first && <span class="walk-mark">{mark}</span>}
      </div>
      <NotesAt place={place} />
    </>
  );
}

/** All of the change, with the files that no stop shows in a group of their own. */
function Files() {
  const { walk } = useWalking();
  const rest = unnamed(walk);
  const named = walk.files.filter((file) => !rest.includes(file));
  const phone = usePhone();
  const groups: [string, FileChange[]][] = [
    ["In no stop", rest],
    ["In a stop", named],
  ];
  return (
    <div class="walk files">
      <div class="walk-scroll">
        <nav class="walk-story" aria-label="Files">
          <About walk={walk} />
          {groups.map(([name, files]) => (
            <div key={name}>
              <h2 class="walk-group">{name}</h2>
              <ul class="walk-tree">
                {files.map((file) => (
                  <li key={file.path}>
                    <button
                      type="button"
                      onClick={() =>
                        document
                          .getElementById(`file-${file.path}`)
                          ?.scrollIntoView({ block: "start", behavior: "smooth" })
                      }
                    >
                      <span class="walk-path">{file.path}</span>
                      <Size added={file.added} removed={file.removed} />
                    </button>
                  </li>
                ))}
              </ul>
            </div>
          ))}
        </nav>
        <div class="walk-thing">
          {groups.map(([name, files]) => (
            <div key={name} class="walk-group-files">
              <h2 class="walk-group">{name}</h2>
              {files.map((file) => {
                const number = stopOf(walk, file.path);
                return (
                  <File
                    key={file.path}
                    file={file}
                    folded={phone}
                    stop={
                      number !== null && (
                        <a class="button small" href={toStop(walk.id, number)}>
                          Stop {number}
                        </a>
                      )
                    }
                  />
                );
              })}
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}

/** Where a note stands, as a link there. */
function Where({ note }: { note: Note }) {
  const { walk } = useWalking();
  const { file, stop, line } = note.place;
  const index = walk.stops.findIndex(({ id }) => id === stop);
  const at = file ? (stopOf(walk, file) ?? "files") : index + 1;
  const code = walk.files
    .find(({ path }) => path === file)
    ?.hunks.flatMap(({ lines }) => lines)
    .find(({ key }) => key === line);
  return (
    <>
      <a class="walk-place" href={toStop(walk.id, at, `note-${note.id}`)}>
        {placeName(walk, note.place)}
      </a>
      {code && (
        <div class={`walk-line alone ${LOOKS[code.sign]}`}>
          <code>{coloured(code.text.trim())}</code>
        </div>
      )}
    </>
  );
}

const VERDICTS = ["Comment", "Approve", "Ask for changes"] as const;

function Notes({ channel, back }: { channel: number | undefined; back: string }) {
  const { walk, kept } = useWalking();
  const waiting = drafts(kept);
  const open = kept.notes.filter((one) => !one.sent);
  const sent = kept.notes.filter((one) => one.sent);
  const [verdict, setVerdict] = useState<string>(VERDICTS[0]);
  const { sending, failure, send } = useSending(async () => {
    if (walk.kind !== "pull" && channel) await tell(channel, walk, waiting, false);
    kept.send(waiting);
  });
  const pull = walk.kind === "pull";
  return (
    <div class="walk-notes">
      <div class="walk-notes-list">
        {kept.notes.length === 0 && <Empty title="No notes yet" />}
        {open.map((note) => (
          <NoteCard key={note.id} note={note} where={<Where note={note} />} />
        ))}
        {sent.length > 0 && <h2 class="walk-group">{pull ? "On GitHub" : "Sent"}</h2>}
        {sent.map((note) => (
          <NoteCard key={note.id} note={note} where={<Where note={note} />} />
        ))}
      </div>
      <footer class="walk-send">
        <Failure message={failure} />
        {pull && (waiting.length > 0 || sent.length === 0) && (
          <fieldset class="tabs">
            <legend class="hidden">Review</legend>
            {VERDICTS.map((one) => (
              <button
                key={one}
                type="button"
                aria-pressed={one === verdict}
                onClick={() => setVerdict(one)}
              >
                {one}
              </button>
            ))}
          </fieldset>
        )}
        <div class="buttons">
          {(waiting.length > 0 || (pull && sent.length === 0)) && (
            <button
              type="button"
              class={walk.kind === "plan" ? "button" : "button strong"}
              disabled={sending || waiting.length === 0}
              onClick={() => void send()}
            >
              {pull
                ? `Post ${many(waiting.length, "note")} to GitHub`
                : `Send ${many(waiting.length, "note")}`}
            </button>
          )}
          {walk.kind === "plan" && <Go />}
          {waiting.length === 0 && sent.length > 0 && !pull && (
            <a class="button" href={back}>
              Open #{walk.channel}
            </a>
          )}
        </div>
      </footer>
    </div>
  );
}

/** Lets the plan be built, with the notes that are still here. */
function Go() {
  const { walk, kept } = useWalking();
  const waiting = drafts(kept);
  const channels = useQuery(queries.conversations()).data?.conversations ?? [];
  const channel = channels.find((one) => one.kind === "channel" && one.name === walk.channel)?.id;
  const { sending, send } = useSending(async () => {
    if (channel) await tell(channel, walk, waiting, true);
    kept.send(waiting);
    kept.goAhead();
  });
  if (kept.went) return <span class="state state-done">You said go</span>;
  return (
    <button type="button" class="button strong" disabled={sending} onClick={() => void send()}>
      {waiting.length > 0 ? `Go, with ${many(waiting.length, "note")}` : "Go"}
    </button>
  );
}

/** The notes reach the agent as one message of the person. */
function tell(channel: number, walk: Walkthrough, notes: Note[], went: boolean) {
  const head = went ? `Go: **${walk.title}**` : `Notes on **${walk.title}**`;
  const list = notes.map((one) => `- **${placeName(walk, one.place)}:** ${one.text}`);
  const text = list.length > 0 ? `${head}\n\n${list.join("\n")}` : head;
  return api.writePost(channel, { text, key: newKey(), attachments: [] });
}
