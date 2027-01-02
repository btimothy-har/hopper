// A mock-up, never merged. The one page that leads the person through a finished change, a plan or a colleague's pull
// request. What it shows is made up, and comes from the prototype.
import { type ComponentChildren, createContext } from "preact";
import { useContext, useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import { walkthroughs } from "../../tests/prototype/walkthroughs";
import { api, queries, useQuery } from "../data";
import { newKey } from "../drafts";
import { Markdown } from "../markdown";
import { go, hrefTo } from "../route";
import { Unread } from "../ui/bits";
import { Failure, Toggle, useSending } from "../ui/Dialog";
import { FoldIcon } from "../ui/icons";
import { usePhone } from "../ui/phone";
import { Empty, Page } from "../ui/Shell";
import { useTitle } from "../ui/title";
import {
  type CodeLine,
  covered,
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

/** A place that is being chosen. `anchor` is the line that was pressed first. */
type Chosen = Place & { anchor?: string };

interface Open {
  walk: Walkthrough;
  kept: KeptWalk;
  /** Where a note is being written. */
  writing: Chosen | null;
  write: (place: Chosen | null) => void;
  point: (mark: string | null) => void;
  /** What is in the field now. It goes along when more lines are chosen. */
  words: { current: string };
  /** The letter that was pressed, so that a folded file with it opens. */
  pointed: string | null;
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
  const answers = kept.notes.filter((one) => !one.read).length;
  const facts = [many(walk.stops.length, "stop")];
  if (walk.files.length > 0) facts.push(many(walk.files.length, "file"));
  return (
    <a class="walk-card" href={toStop(walk.id, answers > 0 ? "notes" : last)}>
      <span class="walk-card-words">
        <span class="walk-card-kind">{KINDS[walk.kind]}</span>
        <strong>{walk.title}</strong>
        <span class="quiet">{facts.join(" · ")}</span>
      </span>
      {waiting > 0 && <span class="state state-claimed">{many(waiting, "note")} not sent</span>}
      {answers > 0 && <span class="state state-done">{many(answers, "answer")}</span>}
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
  const alone = /^page-(\d+)-(before|now)$/.exec(at);
  if (alone) return <Alone walk={walk} stop={Number(alone[1])} now={alone[2] === "now"} />;
  return <Walk key={id} walk={walk} at={at} focus={focus} />;
}

const bare = ({ anchor: _, ...place }: Chosen): Place => place;

function Walk({ walk, at, focus }: { walk: Walkthrough; at: string; focus: string | undefined }) {
  const kept = useKeptWalk(walk);
  const [writing, setWriting] = useState<Chosen | null>(null);
  const [pointed, point] = useState<string | null>(null);
  const words = useRef("");
  const write = (place: Chosen | null) => {
    if (!place) words.current = "";
    setWriting(place);
  };
  /** Nothing that was written is lost by turning to something else. */
  const leave = () => {
    const text = words.current.trim();
    if (writing && text) kept.add(bare(writing), text);
    write(null);
  };
  // biome-ignore lint/correctness/useExhaustiveDependencies: once for each page
  useEffect(leave, [at]);
  const channels = useQuery(queries.conversations()).data?.conversations ?? [];
  const channel = channels.find((one) => one.kind === "channel" && one.name === walk.channel)?.id;
  const back = hrefTo({ view: "channels", conversation: channel ?? null });
  const step = Number(at);
  const waiting = drafts(kept).length;
  const answers = kept.notes.filter((one) => !one.read).length;

  useLayoutEffect(() => {
    if (focus) document.getElementById(focus)?.scrollIntoView({ block: "center" });
  }, [focus]);

  const tabs: [string, string, number | null][] = [["1", "Stops", null]];
  if (walk.files.length > 0) tabs.push(["files", "Diff", walk.files.length]);
  tabs.push(["notes", "Notes", waiting || null]);
  const last = `${kept.seen.at(-1) ?? 1}`;

  return (
    <Walking.Provider value={{ walk, kept, writing, write, words, pointed, point, focus }}>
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
                      go({ view: "walkthrough", id: walk.id, at: to === "1" ? last : to });
                    }}
                  >
                    {name}
                    {count !== null && <span class="walk-count">{count}</span>}
                    {to === "notes" && <Unread count={answers} what="new answers" />}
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
  const { walk, kept, point } = useWalking();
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
    point(null);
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

  const flash = (mark: string) => {
    const found = [...(thing.current?.querySelectorAll(`[data-mark="${mark}"]`) ?? [])];
    found[0]?.scrollIntoView({ block: "center", behavior: "smooth" });
    for (const one of found) {
      one.classList.remove("flash");
      // Reading it makes the browser start the same animation anew.
      one.getBoundingClientRect();
      one.classList.add("flash");
    }
  };
  const show = (mark: string) => {
    point(mark);
    // Once a folded file with that letter has opened.
    setTimeout(() => flash(mark), 50);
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
            ? stop.shows.map((one, index) => (
                <Shown key={index} show={one} stop={stop.id} at={at} />
              ))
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

function Shown({ show, stop, at }: { show: Show; stop: string; at: number }) {
  const { walk } = useWalking();
  switch (show.kind) {
    case "file": {
      const file = walk.files.find(({ path }) => path === show.path);
      return file ? <File file={file} folded={show.folded ?? false} marks /> : null;
    }
    case "running":
      return <Running {...show} at={at} />;
    case "pictures":
      return <Pictures {...show} />;
    case "output":
      return <Output {...show} />;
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

/** One thing in two versions, in the same place, so that what differs jumps out. */
function Versions({
  from,
  tools,
  children,
}: {
  /** Where it comes from, in two or three words. */
  from: string;
  tools?: (now: boolean) => ComponentChildren;
  children: (now: boolean) => ComponentChildren;
}) {
  const [now, setNow] = useState(true);
  return (
    <section class="walk-versions">
      <header>
        <div class="tabs">
          <button type="button" aria-pressed={!now} onClick={() => setNow(false)}>
            Before
          </button>
          <button type="button" aria-pressed={now} onClick={() => setNow(true)}>
            Now
          </button>
        </div>
        <span class="quiet">{from}</span>
        {tools?.(now)}
      </header>
      {children(now)}
    </section>
  );
}

const pageAt = (now: boolean) => (now ? "now" : "before");

/** Both versions stay open behind the switch, so that each is where the person left it. */
function Running({
  name,
  before,
  now: after,
  at,
}: Extract<Show, { kind: "running" }> & { at: number }) {
  const { walk } = useWalking();
  return (
    <Versions
      from="Running now"
      tools={(now) => (
        <a
          class="button small"
          href={toStop(walk.id, `page-${at}-${pageAt(now)}`)}
          target="_blank"
          rel="noopener"
        >
          Open ↗
        </a>
      )}
    >
      {(now) =>
        [false, true].map((is) => (
          <iframe
            key={pageAt(is)}
            class="walk-running"
            title={`${name}, ${pageAt(is)}`}
            sandbox="allow-scripts"
            srcdoc={is ? after : before}
            hidden={is !== now}
          />
        ))
      }
    </Versions>
  );
}

/** One version of the running app with nothing round it. */
function Alone({ walk, stop, now }: { walk: Walkthrough; stop: number; now: boolean }) {
  const shown = walk.stops[stop - 1]?.shows.find((one) => one.kind === "running");
  useTitle(shown ? `${shown.name}, ${pageAt(now)}` : null);
  if (!shown) return <Empty title="There is no page at this address" />;
  return (
    <iframe
      class="walk-alone"
      title={shown.name}
      sandbox="allow-scripts"
      srcdoc={now ? shown.now : shown.before}
    />
  );
}

function Pictures({ from, steps }: Extract<Show, { kind: "pictures" }>) {
  return (
    <Versions from={from}>
      {(now) => (
        <ol class={steps.length > 1 ? "walk-strip" : "walk-strip single"}>
          {steps.map((step) => (
            <li key={step.caption}>
              {now ? step.now : step.before}
              <span>{step.caption}</span>
            </li>
          ))}
        </ol>
      )}
    </Versions>
  );
}

function Output({ from, command, before, now: after }: Extract<Show, { kind: "output" }>) {
  const split = (text: string) => text.trim().split("\n");
  return (
    <Versions from={from}>
      {(now) => {
        const others = split(now ? before : after);
        return (
          <pre class="walk-output">
            <code class="quiet">$ {command}</code>
            {split(now ? after : before).map((line, index) => (
              <code
                key={index}
                class={others.includes(line) ? undefined : now ? "added" : "removed"}
              >
                {line || " "}
              </code>
            ))}
          </pre>
        );
      }}
    </Versions>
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

function NotesAt({ place, stretch }: { place: Place; stretch?: (by: -1 | 1) => void }) {
  const { walk, kept, writing, write, words } = useWalking();
  const phone = usePhone();
  const notes = kept.notes.filter((one) => samePlace(one.place, place));
  return (
    <>
      {notes.map((note) => (
        <NoteCard key={note.id} note={note} />
      ))}
      {writing && samePlace(writing, place) && (
        <NoteEditor
          text={words.current}
          // The keyboard of a phone would cover the lines that are still to be chosen.
          focused={!(phone && writing.line)}
          head={
            writing.line && (
              <div class="walk-range">
                <strong>{placeName(walk, writing).replace(/^.*?, /, "")}</strong>
                <button
                  type="button"
                  class="button small"
                  aria-label="One line more above"
                  onClick={() => stretch?.(-1)}
                >
                  + ↑
                </button>
                <button
                  type="button"
                  class="button small"
                  aria-label="One line more below"
                  onClick={() => stretch?.(1)}
                >
                  + ↓
                </button>
              </div>
            )
          }
          onWrite={(text) => {
            words.current = text;
          }}
          onKeep={(text) => {
            kept.add(bare(writing), text);
            write(null);
          }}
          onClose={() => write(null)}
        />
      )}
    </>
  );
}

function NoteEditor({
  text: given = "",
  head,
  button = "Keep",
  focused = true,
  onWrite,
  onKeep,
  onClose,
}: {
  text?: string;
  head?: ComponentChildren;
  button?: string;
  focused?: boolean;
  onWrite?: (text: string) => void;
  onKeep: (text: string) => void;
  onClose: () => void;
}) {
  const field = useRef<HTMLTextAreaElement>(null);
  const [text] = useState(given);
  const [empty, setEmpty] = useState(text === "");
  // biome-ignore lint/correctness/useExhaustiveDependencies: once, when it opens
  useLayoutEffect(() => {
    if (focused) {
      field.current?.focus({ preventScroll: true });
      field.current?.setSelectionRange(text.length, text.length);
    }
    field.current?.closest("form")?.scrollIntoView({ block: "nearest" });
  }, []);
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
      {head}
      <textarea
        ref={field}
        aria-label="Note"
        rows={2}
        defaultValue={text}
        onInput={({ currentTarget: { value, form } }) => {
          // The field grows, and the buttons under it stay in sight.
          form?.scrollIntoView({ block: "nearest" });
          setEmpty(value.trim() === "");
          onWrite?.(value);
        }}
        onKeyDown={(event) => {
          if (event.key === "Escape") onClose();
          if (event.key === "Enter" && (event.metaKey || event.ctrlKey)) keep();
        }}
      />
      <div class="buttons">
        <button type="submit" class="button small strong" disabled={empty}>
          {button}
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
  const [again, setAgain] = useState(false);
  const pull = walk.kind === "pull";
  const { id, read, sent, talk } = note;
  // Having been here for a moment is having been read.
  // biome-ignore lint/correctness/useExhaustiveDependencies: `kept` is new each time, and does the same
  useEffect(() => {
    if (read) return;
    const timer = setTimeout(() => kept.alter(id, { read: true }), 2000);
    return () => clearTimeout(timer);
  }, [id, read]);
  const waits = sent && talk.at(-1)?.by !== walk.guide;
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
          {talk.map(({ by, text }, index) => (
            <div key={index} class={by ? "walk-answer" : "walk-answer own"}>
              <strong class="walk-by">{by ?? "You"}</strong>
              <Markdown text={text} />
            </div>
          ))}
          {waits && <span class="state state-claimed">{pull ? "On GitHub" : "Sent"}</span>}
          {again && (
            <NoteEditor
              button="Send"
              onKeep={(text) => {
                kept.say(id, text);
                setAgain(false);
              }}
              onClose={() => setAgain(false)}
            />
          )}
          {sent ? (
            !pull &&
            !again &&
            talk.length > 0 && (
              <div class="walk-note-tools">
                <button type="button" class="link" onClick={() => setAgain(true)}>
                  Write again
                </button>
              </div>
            )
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
  const { kept, writing, write, pointed } = useWalking();
  const noted = kept.notes.some(({ place }) => place.file === file.path);
  const [open, setOpen] = useState(!folded || noted);
  const name = fileName(file.path);
  const place = { file: file.path };
  const has = marks && file.hunks.some(({ lines }) => lines.some(({ mark }) => mark === pointed));
  useEffect(() => {
    if (pointed && has) setOpen(true);
  }, [pointed, has]);

  /** The first press chooses a line, and the next one all lines up to another. */
  const choose = (lines: CodeLine[], key: string) => {
    const spot = (one: string | undefined) => lines.findIndex((line) => line.key === one);
    const from = writing?.file === file.path ? spot(writing.anchor) : -1;
    const at = spot(key);
    const [first, last] = from < 0 ? [at, at] : [Math.min(from, at), Math.max(from, at)];
    const line = lines[first]?.key;
    const to = lines[last]?.key;
    if (!line || !to) return;
    const anchor = lines[from]?.key ?? key;
    write({ ...place, line, ...(to === line ? {} : { to }), anchor });
  };
  const stretch = (lines: CodeLine[], by: -1 | 1) => {
    if (!writing) return;
    const all = covered(lines, writing);
    const first = lines.indexOf(all[0] as CodeLine) + (by < 0 ? -1 : 0);
    const last = lines.indexOf(all.at(-1) as CodeLine) + (by > 0 ? 1 : 0);
    const line = lines[first]?.key;
    const to = lines[last]?.key;
    if (!line || !to) return;
    write({ ...place, line, to, anchor: by < 0 ? to : line });
  };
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
            {file.hunks.map(({ lines }, index) => {
              const chosen = writing?.file === file.path ? covered(lines, writing) : [];
              const under = kept.notes
                .filter((one) => one.place.file === file.path)
                .flatMap((one) => covered(lines, one.place));
              return (
                <div key={lines[0]?.key} class={index > 0 ? "walk-hunk gap" : "walk-hunk"}>
                  {lines.map((line, at) => (
                    <Line
                      key={line.key}
                      line={line}
                      file={file.path}
                      mark={marks ? line.mark : undefined}
                      first={lines[at - 1]?.mark !== line.mark}
                      chosen={chosen.includes(line)}
                      noted={under.includes(line)}
                      onChoose={() => choose(lines, line.key)}
                      stretch={(by) => stretch(lines, by)}
                    />
                  ))}
                </div>
              );
            })}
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
  chosen,
  noted,
  onChoose,
  stretch,
}: {
  line: CodeLine;
  file: string;
  mark: string | undefined;
  first: boolean;
  chosen: boolean;
  /** Whether a note covers it. */
  noted: boolean;
  onChoose: () => void;
  stretch: (by: -1 | 1) => void;
}) {
  const { kept } = useWalking();
  const place = { file, line: line.key };
  const looks = ["walk-line", LOOKS[line.sign]];
  if (mark) looks.push("marked");
  if (chosen) looks.push("chosen");
  if (noted) looks.push("noted");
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
          onChoose();
        }}
      >
        <button type="button" class="walk-line-number" aria-label={`Note on line ${line.number}`}>
          {line.number}
        </button>
        <span class="walk-sign">{line.sign}</span>
        <code style={hanging(line.text)}>{coloured(line.text)}</code>
        {mark && first && <span class="walk-mark">{mark}</span>}
      </div>
      <NotesAt place={place} stretch={stretch} />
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
  const { file, stop } = note.place;
  const index = walk.stops.findIndex(({ id }) => id === stop);
  const at = file ? (stopOf(walk, file) ?? "files") : index + 1;
  const code =
    walk.files
      .find(({ path }) => path === file)
      ?.hunks.flatMap(({ lines }) => covered(lines, note.place)) ?? [];
  return (
    <>
      <a class="walk-place" href={toStop(walk.id, at, `note-${note.id}`)}>
        {placeName(walk, note.place)}
      </a>
      {code.length > 0 && (
        <div class="walk-quote">
          {code.slice(0, 4).map((line) => (
            <div key={line.key} class={`walk-line alone ${LOOKS[line.sign]}`}>
              <code style={hanging(line.text)}>{coloured(line.text)}</code>
            </div>
          ))}
          {code.length > 4 && <span class="quiet">{many(code.length - 4, "more line")}</span>}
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

/** Each note goes to the agent, which answers there. The channel only hears that it happened. */
function tell(channel: number, walk: Walkthrough, notes: Note[], went: boolean) {
  const count = many(notes.length, "note");
  const sent = notes.length > 0 ? `, with ${count}` : "";
  const text = went ? `Go: **${walk.title}**${sent}` : `${count} on **${walk.title}**`;
  return api.writePost(channel, { text, key: newKey(), attachments: [] });
}
