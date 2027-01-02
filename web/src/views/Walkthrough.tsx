// A trial, never merged. The one page that leads the person through a finished change, a plan or a colleague's pull
// request. It draws whatever payload it is given.
import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import { known } from "../../tests/prototype/walkthroughs";
import { api, queries, useQuery } from "../data";
import { newKey } from "../drafts";
import { Markdown } from "../markdown";
import { go, hrefTo } from "../route";
import { Unread } from "../ui/bits";
import { Failure, useSending } from "../ui/Dialog";
import { FoldIcon } from "../ui/icons";
import { usePhone } from "../ui/phone";
import { Empty, Page } from "../ui/Shell";
import {
  type FileChange,
  type KeptWalk,
  type Note,
  stopOf,
  unnamed,
  useKeptWalk,
  useWalk,
  type Walk,
} from "../walkthrough";
import { NoteCard, NotesAt } from "./WalkNotes";
import { CodeFile, coloured, hanging, Size, ThingView } from "./WalkThings";
import { type Chosen, type Found, many, toStop, useWalking, Walking } from "./walking";

const KINDS = { change: "Walkthrough", plan: "Plan", pull: "Pull request" } as const;

/** The notes that are still to go out. What an agent suggests only counts once the person picked it. */
const drafts = ({ notes }: KeptWalk) =>
  notes.filter((one) => !one.sent && (one.by === null || one.picked));

/** What a post in a channel has under its words, to open the walkthrough. */
export function WalkthroughCard({ id }: { id: string }) {
  const walk = useWalk(known.find((one) => one.id === id));
  return walk && <Card walk={walk} />;
}

function Card({ walk }: { walk: Walk }) {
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
  const one = known.find((each) => each.id === id);
  const walk = useWalk(one);
  if (!one) {
    return (
      <Page title="Not found">
        <Empty title="There is no walkthrough at this address" />
      </Page>
    );
  }
  return walk?.id === id ? <Open key={id} walk={walk} at={at} focus={focus} /> : null;
}

function Open({ walk, at, focus }: { walk: Walk; at: string; focus: string | undefined }) {
  const kept = useKeptWalk(walk);
  const [writing, setWriting] = useState<Chosen | null>(null);
  const words = useRef("");
  const write = (place: Chosen | null) => {
    if (!place) words.current = "";
    setWriting(place);
  };
  const [pointed, setPointed] = useState<{ letter: string; count: number } | null>(null);
  const [told, setTold] = useState<Record<string, Found>>({});
  const tell = useCallback(
    (thing: string, found: Found) => setTold((all) => ({ ...all, [thing]: found })),
    [],
  );
  /** Nothing that was written is lost by turning to something else. */
  const leave = () => {
    const text = words.current.trim();
    if (writing && text) {
      const { anchor: _, ...place } = writing;
      kept.add(place, text);
    }
    write(null);
    setPointed(null);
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
    if (!focus) return;
    // Things come in one after the other, and push each other down.
    const look = () => document.getElementById(focus)?.scrollIntoView({ block: "center" });
    const timers = [0, 150, 500].map((wait) => setTimeout(look, wait));
    return () => timers.forEach(clearTimeout);
  }, [focus]);

  const tabs: [string, string, number | null][] = [["1", "Stops", null]];
  if (walk.files.length > 0) tabs.push(["files", "Diff", walk.files.length]);
  tabs.push(["notes", "Notes", waiting || null]);
  const last = `${kept.seen.at(-1) ?? 1}`;

  return (
    <Walking.Provider value={{ walk, kept, writing, write, words, pointed, tell, focus }}>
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
                    onClick={() =>
                      go({ view: "walkthrough", id: walk.id, at: to === "1" ? last : to })
                    }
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
          {step > 0 && (
            <Stops
              step={step}
              back={back}
              told={told}
              onPoint={(letter) => setPointed((now) => ({ letter, count: (now?.count ?? 0) + 1 }))}
            />
          )}
        </Page>
      </div>
    </Walking.Provider>
  );
}

function About({ walk }: { walk: Walk }) {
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

/**
 * The words of a stop. A letter that begins a paragraph stands beside it, and any other where it is. One that points to
 * nothing stays the words that it is.
 */
function Words({
  text,
  points,
  onPoint,
}: {
  text: string;
  points: (letter: string) => boolean;
  onPoint: (letter: string) => void;
}) {
  const button = (letter: string) => (
    <button
      type="button"
      class="walk-mark"
      aria-label={`Show ${letter}`}
      onClick={() => onPoint(letter)}
    >
      {letter}
    </button>
  );
  const inline = (letter: string) => (points(letter) ? button(letter) : null);
  const whole = text.includes("```");
  return (
    <>
      {(whole ? [text] : text.split(/\n\s*\n/)).map((paragraph) => {
        const [, letter = "", rest = ""] = /^\**\(([A-Z])\)\**\s*([\s\S]*)$/.exec(paragraph) ?? [];
        const leads = letter !== "" && points(letter);
        return (
          <div key={paragraph} class={leads ? "walk-word marked" : "walk-word"}>
            {leads && button(letter)}
            <Markdown text={leads ? rest : paragraph} letter={inline} />
          </div>
        );
      })}
    </>
  );
}

/** One stop at a time: the words on the left and what they speak of on the right, or under them on a phone. */
function Stops({
  step,
  back,
  told,
  onPoint,
}: {
  step: number;
  back: string;
  /** Which letters each thing found, once it is drawn. */
  told: Record<string, Found>;
  onPoint: (letter: string) => void;
}) {
  const { walk, kept } = useWalking();
  const { see } = kept;
  const rest = unnamed(walk);
  const count = walk.stops.length + (rest.length > 0 ? 1 : 0);
  const at = Math.min(step, count);
  const stop = walk.stops[at - 1];
  const [listing, setListing] = useState(false);
  const waiting = drafts(kept).length;

  // biome-ignore lint/correctness/useExhaustiveDependencies: once for each stop
  useEffect(() => {
    see(at);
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

  const points = (letter: string) =>
    (stop?.show ?? []).some((thing, index) => {
      if (!thing.versions.some((one) => letter in one.points)) return false;
      const found = told[`${at}/${index}`];
      // Until a thing is drawn it is trusted.
      return !found || (found[letter] ?? 0) > 0;
    });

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
                <li key={number} class={open ? "open" : undefined}>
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
                      {stop && <Words text={stop.words} points={points} onPoint={onPoint} />}
                      {!stop && <p>The stops leave out {many(rest.length, "file")}.</p>}
                      {stop && <NoteOnStop number={at} title={stop.title} />}
                    </div>
                  )}
                </li>
              );
            })}
          </ol>
        </section>
        <div class="walk-thing">
          {stop
            ? stop.show.map((one, index) => (
                <ThingView key={index} thing={one} stop={at} index={index} />
              ))
            : rest.map((file) => <CodeFile key={file.path} file={file} stop={at} />)}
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

function NoteOnStop({ number, title }: { number: number; title: string }) {
  const { kept, writing, write } = useWalking();
  const on = `stop:${number}`;
  return (
    <div class="walk-annotated">
      <NotesAt on={on} />
      {writing?.on !== on && !kept.went && (
        <button
          type="button"
          class="link"
          onClick={() => write({ on, stop: number, label: `Stop ${number}, “${title}”` })}
        >
          Note on this stop
        </button>
      )}
    </div>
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
                  <CodeFile
                    key={file.path}
                    file={file}
                    stop={number ?? walk.stops.length + 1}
                    folded={phone}
                    stops={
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

const SIGNS: Record<string, string> = { n: "added", o: "removed" };
const QUOTED = 4;

/** Where a note stands, as a link there. */
function Where({ note: { id, place } }: { note: Note }) {
  const { walk } = useWalking();
  const path = place.on.startsWith("file:") ? place.on.slice(5) : null;
  const at = path ? (stopOf(walk, path) ?? "files") : place.stop;
  const lines = place.quote?.split("\n") ?? [];
  return (
    <>
      <a class="walk-place" href={toStop(walk.id, at, `note-${id}`)}>
        {place.label}
      </a>
      {path && lines.length > 0 && (
        <div class="walk-quote">
          {lines.slice(0, QUOTED).map((line, index) => (
            <div key={index} class={`walk-line alone ${SIGNS[place.first?.[0] ?? ""]}`}>
              <code style={hanging(line)}>{coloured(line)}</code>
            </div>
          ))}
          {lines.length > QUOTED && (
            <span class="quiet">{many(lines.length - QUOTED, "more line")}</span>
          )}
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
function tell(channel: number, walk: Walk, notes: Note[], went: boolean) {
  const count = many(notes.length, "note");
  const sent = notes.length > 0 ? `, with ${count}` : "";
  const text = went ? `Go: **${walk.title}**${sent}` : `${count} on **${walk.title}**`;
  return api.writePost(channel, { text, key: newKey(), attachments: [] });
}
