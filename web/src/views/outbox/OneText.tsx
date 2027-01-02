import type { ComponentChildren, RefObject } from "preact";
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "preact/hooks";
import { Markdown } from "../../markdown";
import {
  act,
  type Fact,
  factsIn,
  isWaiting,
  lastLine,
  type Note,
  newest,
  type OutText,
  type Part,
  partsChanged,
  partsOf,
  type Turn,
  unsent,
  wordsChanged,
} from "../../outbox";
import { hrefTo } from "../../route";
import { ActionButton, Failure, Field, FormDialog, useSending } from "../../ui/Dialog";
import { usePhone } from "../../ui/phone";
import { Page } from "../../ui/Shell";
import { answersIn, type Subject } from "../../walkthrough/comments";
import type { Place as About, Comment } from "../../wire";
import { clock, counted, dayName, personName } from "../../words";
import { CommentCard } from "../walkthrough/Comments";
import { coloured } from "../walkthrough/colours";
import { CommentingContext, type Writing } from "../walkthrough/commenting";
import { Places, useChoosing } from "../walkthrough/Places";
import { FromContext } from "../walkthrough/source";

interface Next {
  title: string;
  href: string;
  left: number;
}

const noteKey = ({ id }: Note) => `n-${id}`;
const short = (text: string) => (text.length > 60 ? `${text.slice(0, 57)}…` : text);

/** The parts of a text as places of a walkthrough: what stands there is the key, and a comment keeps to its version. */
function subjectOf({ versions, title }: OutText, parts: Part[], notes: Note[]): Subject {
  const on = { on: "thing", stop: 1, thing: 1, version: versions.length } as const;
  const places = [
    ...parts.map(({ key, text }) => ({ key, text })),
    ...notes.map((note) => ({ key: noteKey(note), text: note.text })),
  ];
  const has = (about: About) => about.on === "thing" && about.version === on.version;
  return {
    slot: "text",
    name: title,
    whole: { ...on, at: null },
    places,
    list: "part",
    from: ({ key }) => {
      const spot = { words: key, number: null };
      return { ...on, at: { first: spot, last: spot } };
    },
    ends: (about) => {
      if (!has(about) || about.on !== "thing" || !about.at) return null;
      const key = about.at.first.words;
      const found = places.find((place) => place.key === key);
      return found ? [found, found] : null;
    },
    has,
  };
}

/** One text: where it goes, how its readers will see it, and what the person says to it. */
export function OneText({
  one,
  back,
  next,
  tools,
}: {
  one: OutText;
  back: string;
  next: Next | undefined;
  tools: ComponentChildren;
}) {
  const { id, worksite, ticket, author, comments, link, subject: mail } = one;
  const agent = author.kind === "foreman" ? "the Foreman" : personName(author);
  const version = newest(one);
  const earlier = one.versions.at(-2);
  const open = isWaiting(one);
  const [writing, write] = useState<Writing | null>(null);
  const [editing, setEditing] = useState<string | null>(null);
  const [compares, setComparing] = useState(true);
  // What went out is shown as it went out.
  const comparing = compares && open;
  const parts = useMemo(() => partsOf(version.text, one.looks), [version.text, one.looks]);
  const subject = subjectOf(one, parts, version.notes);
  const changed = useMemo(
    () =>
      earlier && comparing
        ? partsChanged(partsOf(earlier.text, one.looks), parts)
        : new Map<string, { was: string }>(),
    [earlier, comparing, parts, one.looks],
  );
  const wasNote = (note: Note) =>
    comparing
      ? earlier?.notes.find((old) => old.id === note.id && old.text !== note.text)
      : undefined;
  const left = comparing
    ? (earlier?.notes.filter((old) => !version.notes.some((note) => note.id === old.id)) ?? [])
    : [];

  const labelOf = (about: About) => {
    const key = about.on === "thing" ? about.at?.first.words : undefined;
    const place = subject.places.find((one) => one.key === key);
    return place ? `“${short(place.text.replace(/[*`#]/g, "").trim())}”` : "All of it";
  };
  const sendBack = () => act(id, { do: "send_back" });
  const from = {
    worksite,
    number: id,
    own: {
      keep: (place: About, text: string) =>
        act(id, { do: "comment", place, label: labelOf(place), text }),
      edit: (number: number, text: string) => act(id, { do: "edit_comment", number, text }),
      remove: (number: number) => act(id, { do: "remove_comment", number }),
      now: { name: `Send back to ${agent}`, run: sendBack },
      asks: `What should ${agent} change?`,
    },
  };
  const commenting = {
    comments,
    answers: answersIn(comments),
    writing,
    write: (next: Writing | null) => {
      if (open || next === null) write(next);
    },
    sought: null,
    seek: () => {},
    isNew: () => false,
    see: () => {},
    draftOf: (what: string) => `outbox:${id}:${what}`,
  };
  const root = useRef<HTMLDivElement>(null);
  const facts = factsIn(one);
  useMarked(root, facts);
  const unchecked = facts.filter(({ checked }) => !checked).length;
  const isEditing = open && editing !== null;

  return (
    <Page
      title={one.title}
      titled={false}
      back={back}
      tools={tools}
      foot={
        // A comment that is being written has its own buttons, and a phone has no room for both.
        writing !== null ? null : isEditing ? (
          <EditFoot
            onSave={() => act(id, { do: "edit", note: null, text: editing })}
            onClose={() => setEditing(null)}
          />
        ) : (
          <Foot
            one={one}
            agent={agent}
            next={next}
            onEdit={() => {
              write(null);
              setEditing(version.text);
            }}
          />
        )
      }
    >
      <FromContext.Provider value={from}>
        <CommentingContext.Provider value={commenting}>
          <div class="out" ref={root}>
            <p class="out-to">
              {one.where} · {one.readers}
              {link && " · "}
              {link && (
                <a class="out-open" href={link.href} target="_blank" rel="noopener noreferrer">
                  {link.name} ↗
                </a>
              )}
            </p>
            <p class="out-summary">{one.summary}</p>
            <Context one={one} />
            <Thread turns={one.thread} />
            <Again one={one} comparing={comparing} onCompare={() => setComparing(!comparing)} />
            {facts.length > 0 && (
              <button
                type="button"
                class="link out-rests"
                onClick={() =>
                  root.current?.querySelector(".out-facts")?.scrollIntoView({ block: "center" })
                }
              >
                <span class="fact-mark">{counted(facts.length, "fact")}</span> in it
                {unchecked > 0 && <strong>, {unchecked} not checked</strong>} ↓
              </button>
            )}
            <article class={open ? "paper open" : "paper"} aria-label="The text">
              {mail && (
                <p class="paper-head">
                  <span class="quiet">Subject</span> <strong>{mail}</strong>
                </p>
              )}
              {one.verdict && (
                <p class="paper-head">
                  <strong>{one.verdict}</strong>{" "}
                  <span class="quiet">
                    with {counted(version.notes.length, "comment")} at lines of code
                  </span>
                </p>
              )}
              {isEditing ? (
                <>
                  <textarea
                    class="paper-edit"
                    aria-label="The text"
                    value={editing}
                    onInput={(event) => setEditing(event.currentTarget.value)}
                  />
                  {version.notes.length > 0 && (
                    <p class="paper-last">
                      The {counted(version.notes.length, "comment")} at lines stay. Each has its own
                      “Change”.
                    </p>
                  )}
                </>
              ) : (
                <Places subject={subject}>
                  {parts.map((part, index) => (
                    <PartRow
                      key={part.key}
                      name={part.key}
                      isFirst={index === 0}
                      isPoint={part.isPoint}
                    >
                      <PartText part={part} looks={one.looks} was={changed.get(part.key)?.was} />
                    </PartRow>
                  ))}
                  <p class="paper-last">{lastLine(one)}</p>
                  <Notes
                    id={id}
                    open={open}
                    notes={version.notes}
                    wasOf={(note) => wasNote(note)?.text}
                  />
                  {left.map((note) => (
                    <p key={note.id} class="note-left">
                      Left out: <del>{note.text}</del>
                    </p>
                  ))}
                </Places>
              )}
            </article>
            {open && !isEditing && (
              <div class="out-under">
                <span class="quiet">Press a part of the text to say what is wrong with it.</span>
                <button
                  type="button"
                  class="link"
                  onClick={() => write({ slot: subject.slot, about: subject.whole, anchor: null })}
                >
                  Comment on all of it
                </button>
              </div>
            )}
            <Facts one={one} />
            <details class="out-command">
              <summary>The command that sends it</summary>
              <pre>
                <code>{one.command}</code>
              </pre>
              <p class="quiet">It runs once, on this machine, and is given the text above.</p>
            </details>
            <p class="out-why">
              Written by {agent}
              {ticket !== null && (
                <>
                  {" "}
                  for <a href={hrefTo({ view: "ticket", worksite, number: ticket })}>#{ticket}</a>
                </>
              )}
              . You are asked, because {one.why}.
            </p>
          </div>
        </CommentingContext.Provider>
      </FromContext.Provider>
    </Page>
  );
}

/** A phone shows the first lines until it is asked for more: the text itself has to be in sight. */
function Cut({ lines, children }: { lines: 2 | 3; children: ComponentChildren }) {
  const phone = usePhone();
  const [whole, setWhole] = useState(!phone);
  const [long, setLong] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const { current: element } = box;
    if (element && !whole) setLong(element.scrollHeight > element.clientHeight + 2);
  }, [whole]);
  return (
    <div ref={box} class={whole ? "out-cut" : `out-cut to-${lines}`}>
      {children}
      {!whole && long && (
        <button type="button" class="link" onClick={() => setWhole(true)}>
          … More
        </button>
      )}
    </div>
  );
}

const Context = ({ one }: { one: OutText }) => (
  <div class="out-about">
    <Cut lines={2}>
      <Markdown text={one.about} worksite={one.worksite} />
    </Cut>
    {one.promise && (
      <p>
        <strong>You promise:</strong> {one.promise}
      </p>
    )}
  </div>
);

/** What was said before. The last words are in sight. */
function Thread({ turns }: { turns: Turn[] }) {
  const [open, setOpen] = useState(false);
  const last = turns.at(-1);
  if (!last) return null;
  const earlier = turns.slice(0, -1);
  return (
    <div class="out-thread">
      {open && earlier.map((turn) => <Said key={turn.at} turn={turn} />)}
      <Said turn={last}>
        {earlier.length > 0 && !open && (
          <button type="button" class="link" onClick={() => setOpen(true)}>
            {earlier.length} earlier
          </button>
        )}
      </Said>
    </div>
  );
}

const Said = ({
  turn: { who, at, text },
  children,
}: {
  turn: Turn;
  children?: ComponentChildren;
}) => (
  <blockquote class="out-before">
    <div class="out-before-head">
      <strong>{who}</strong>
      <span class="quiet">{dayName(at, Date.now()).replace(/^\w+day /, "")}</span>
      {children}
    </div>
    <Cut lines={3}>
      <Markdown text={text} />
    </Cut>
  </blockquote>
);

/** What could be wrong in it, and who says so. */
function Facts({ one }: { one: OutText }) {
  const facts = factsIn(one);
  if (facts.length === 0) return null;
  const sorted = [...facts].sort((a, b) => Number(a.checked) - Number(b.checked));
  return (
    <section class="out-facts" aria-label="What it rests on">
      <h3>What it rests on</h3>
      <ul>
        {sorted.map(({ words, from, checked }) => (
          <li key={words}>
            “{words}”{!checked && <span class="state agent-blocked">Not checked</span>}
            <Markdown text={from} worksite={one.worksite} />
          </li>
        ))}
      </ul>
    </section>
  );
}

/** Underlines the words of the facts where they stand, and leaves the text itself as it is. */
function useMarked(root: RefObject<HTMLElement | null>, facts: Fact[]) {
  useEffect(() => {
    const paper = root.current?.querySelector(".paper");
    if (!paper || !("highlights" in CSS)) return;
    const ranges: Range[] = [];
    const walk = document.createTreeWalker(paper, NodeFilter.SHOW_TEXT);
    for (let node = walk.nextNode(); node; node = walk.nextNode()) {
      for (const { words } of facts) {
        const at = node.textContent?.indexOf(words) ?? -1;
        if (at < 0) continue;
        const range = new Range();
        range.setStart(node, at);
        range.setEnd(node, at + words.length);
        ranges.push(range);
      }
    }
    CSS.highlights.set("fact", new Highlight(...ranges));
  });
  useEffect(() => () => void CSS.highlights?.delete("fact"), []);
}

/** What the person asked for before, and what came of it. */
function Again({
  one,
  comparing,
  onCompare,
}: {
  one: OutText;
  comparing: boolean;
  onCompare: () => void;
}) {
  if (one.versions.length < 2 || !isWaiting(one)) return null;
  const sent = one.comments.filter((one) => one.place.on !== "comment" && one.sent_at !== null);
  const isMine = newest(one).by === "you";
  return (
    <div class="out-again">
      <div class="out-again-head">
        <strong>{isMine ? "You changed the words." : "New version"}</strong>
        <button type="button" class="link" aria-pressed={comparing} onClick={onCompare}>
          {comparing ? "Hide what changed" : "Show what changed"}
        </button>
      </div>
      {sent.length > 0 && !isMine && (
        <details>
          <summary>Your {counted(sent.length, "comment")}, answered</summary>
          {sent.map((comment: Comment) => (
            <CommentCard key={comment.number} comment={comment} where={comment.label} />
          ))}
        </details>
      )}
    </div>
  );
}

/** Something that can be pressed to comment on it, with the comments under it. */
function PartRow({
  name,
  isFirst = false,
  isPoint = false,
  children,
}: {
  name: string;
  isFirst?: boolean;
  isPoint?: boolean;
  children: ComponentChildren;
}) {
  const { lookOf, under } = useChoosing();
  return (
    <>
      <div
        class={["part", isPoint && "point", lookOf(name)].filter(Boolean).join(" ")}
        data-place={name}
      >
        {children}
        <button
          type="button"
          class="place-button part-button"
          aria-label="Say what is wrong here"
          tabIndex={isFirst ? 0 : -1}
        >
          +
        </button>
      </div>
      {under(name)}
    </>
  );
}

const Changes = ({ was, now }: { was: string; now: string }) => (
  <p class="changes">
    {wordsChanged(was, now).map(({ is, text }, index) => {
      if (is === "gone") return <del key={index}>{text}</del>;
      if (is === "new") return <ins key={index}>{text}</ins>;
      return text;
    })}
  </p>
);

function PartText({
  part,
  looks,
  was,
}: {
  part: Part;
  looks: OutText["looks"];
  was: string | undefined;
}) {
  if (was !== undefined) {
    const changes = <Changes was={was} now={part.text} />;
    if (!part.isPoint) return changes;
    return (
      <ul class="changed-point">
        <li>{changes}</li>
      </ul>
    );
  }
  // Without a worksite: a `#12` in it is a number of where it goes, and not a ticket here.
  return looks === "plain" ? <p class="plain">{part.text}</p> : <Markdown text={part.text} />;
}

/** What a review says at lines, each under the lines that it is about. */
function Notes({
  id,
  open,
  notes,
  wasOf,
}: {
  id: number;
  open: boolean;
  notes: Note[];
  wasOf: (note: Note) => string | undefined;
}) {
  return (
    <>
      {[...new Set(notes.map(({ path }) => path))].map((path) => (
        <section key={path} class="note-file" aria-label={path}>
          <h3>{path}</h3>
          {notes
            .filter((note) => note.path === path)
            .map((note) => (
              <OneNote key={note.id} id={id} open={open} note={note} was={wasOf(note)} />
            ))}
        </section>
      ))}
    </>
  );
}

function OneNote({
  id,
  open,
  note,
  was,
}: {
  id: number;
  open: boolean;
  note: Note;
  was: string | undefined;
}) {
  const [words, setWords] = useState<string | null>(null);
  const { sending, failure, send } = useSending(
    () => act(id, { do: "edit", note: note.id, text: words ?? "" }),
    () => setWords(null),
  );
  return (
    <div class="note">
      <div class="lines">
        {note.code.map((line, index) => (
          <div
            key={index}
            class={`line ${line.startsWith("+") ? "added" : line.startsWith("-") ? "removed" : ""}`}
          >
            <span class="line-number">{note.from + index}</span>
            <span class="line-sign">{line.slice(0, 1)}</span>
            <code>{coloured(line.slice(1))}</code>
          </div>
        ))}
      </div>
      {words === null ? (
        <PartRow name={noteKey(note)}>
          {was === undefined ? (
            <Markdown text={note.text} />
          ) : (
            <Changes was={was} now={note.text} />
          )}
          {open && (
            <div class="said-tools">
              <button type="button" class="link" onClick={() => setWords(note.text)}>
                Change
              </button>
              <ActionButton
                name="Leave out"
                look="link"
                action={() => act(id, { do: "leave_out", note: note.id })}
              />
            </div>
          )}
        </PartRow>
      ) : (
        <form
          class="note-edit"
          onSubmit={(event) => {
            event.preventDefault();
            void send();
          }}
        >
          <textarea
            class="paper-edit"
            aria-label="The comment"
            value={words}
            onInput={(event) => setWords(event.currentTarget.value)}
          />
          <Failure message={failure} />
          <div class="buttons">
            <button type="submit" class="button small strong" disabled={sending || !words.trim()}>
              Save
            </button>
            <button type="button" class="button small" onClick={() => setWords(null)}>
              Cancel
            </button>
          </div>
        </form>
      )}
    </div>
  );
}

function EditFoot({ onSave, onClose }: { onSave: () => Promise<void>; onClose: () => void }) {
  const { sending, failure, send } = useSending(onSave, onClose);
  return (
    <div class="out-foot">
      <Failure message={failure} />
      <div class="buttons">
        <button type="button" class="button strong" disabled={sending} onClick={() => void send()}>
          Keep my words
        </button>
        <button type="button" class="button" onClick={onClose}>
          Cancel
        </button>
      </div>
    </div>
  );
}

function Seconds({ until }: { until: number }) {
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), 200);
    return () => clearInterval(timer);
  }, []);
  return <>{Math.max(1, Math.ceil((until - now) / 1000))}</>;
}

/** What can be done with it now, or what became of it. */
function Foot({
  one,
  agent,
  next,
  onEdit,
}: {
  one: OutText;
  agent: string;
  next: Next | undefined;
  onEdit: () => void;
}) {
  const { id, state } = one;
  const [dropping, setDropping] = useState(false);
  const approve = useSending(() => act(id, { do: "approve" }));
  const back = useSending(() => act(id, { do: "send_back" }));
  const waiting = unsent(one).length;
  const onwards = next && (
    <a class="button" href={next.href}>
      Next: {next.title}
    </a>
  );
  const foot = (words: ComponentChildren, buttons?: ComponentChildren) => (
    <div class="out-foot">
      <div class="out-news" role="status">
        {words}
      </div>
      {buttons && <div class="buttons">{buttons}</div>}
    </div>
  );

  switch (state.is) {
    case "leaving":
      return foot(
        <p>
          <strong>
            Goes out in <Seconds until={state.at} />…
          </strong>
        </p>,
        <ActionButton name="Stop, not yet" action={() => act(id, { do: "stop" })} />,
      );
    case "sending":
      return foot(<p>Sending…</p>);
    case "sent":
      return foot(
        <p>
          <strong>Sent</strong> at {clock(state.at)}.{" "}
          {state.link && (
            <a href={state.link} target="_blank" rel="noopener noreferrer">
              See it on {state.place} ↗
            </a>
          )}
        </p>,
        onwards,
      );
    case "back":
      return foot(
        <p>
          <strong>Back with {agent}.</strong> The new version comes here.
        </p>,
        onwards,
      );
    case "dropped":
      return foot(
        <p>
          <strong>Not sent.</strong> {agent === "the Foreman" ? "The Foreman" : agent} knows
          {state.why ? `, and why: “${state.why}”` : "."}
        </p>,
        onwards,
      );
    default:
  }
  return (
    <div class="out-foot">
      {state.is === "failed" && (
        <div class="out-failed" role="alert">
          <strong>It could not be sent.</strong> This came back:
          <pre>{state.said}</pre>
          {agent === "the Foreman" ? "The Foreman" : agent} knows. Nobody tries again before you do.
        </div>
      )}
      <Failure message={approve.failure ?? back.failure} />
      <div class="buttons">
        {waiting > 0 && (
          <button
            type="button"
            class="button strong"
            disabled={back.sending}
            onClick={() => void back.send()}
          >
            Send back with {counted(waiting, "comment")}
          </button>
        )}
        <button
          type="button"
          class={waiting > 0 ? "button" : "button strong"}
          disabled={approve.sending}
          onClick={() => void approve.send()}
        >
          {state.is === "failed"
            ? "Try again"
            : waiting > 0
              ? "Send it as it is"
              : "Approve and send"}
        </button>
        <button type="button" class="button" onClick={onEdit}>
          Edit
        </button>
        <button type="button" class="button" onClick={() => setDropping(true)}>
          Don’t send
        </button>
      </div>
      {dropping && <DropDialog one={one} agent={agent} onClose={() => setDropping(false)} />}
    </div>
  );
}

function DropDialog({ one, agent, onClose }: { one: OutText; agent: string; onClose: () => void }) {
  const [why, setWhy] = useState("");
  return (
    <FormDialog
      title={`Don’t send “${one.title}”?`}
      submit="Don’t send"
      onClose={onClose}
      onSubmit={() => act(one.id, { do: "drop", why: why.trim() })}
    >
      <Field label="Why not?" hint={`For ${agent} alone. You can leave it empty.`}>
        <textarea rows={2} value={why} onInput={(event) => setWhy(event.currentTarget.value)} />
      </Field>
    </FormDialog>
  );
}
