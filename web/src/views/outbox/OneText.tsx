import type { ComponentChildren } from "preact";
import { useEffect, useMemo, useRef, useState } from "preact/hooks";
import { Markdown } from "../../markdown";
import {
  act,
  isWaiting,
  lastLine,
  newest,
  type OutText,
  type Part,
  partsChanged,
  partsOf,
  type Remark,
  unsent,
  wordsChanged,
} from "../../outbox";
import { ActionButton, Failure, Field, FormDialog, useSending } from "../../ui/Dialog";
import { Page } from "../../ui/Shell";
import { answersIn, type Subject } from "../../walkthrough/comments";
import type { Place as About } from "../../wire";
import { clock, personName } from "../../words";
import { coloured } from "../walkthrough/colours";
import { CommentingContext, type Writing } from "../walkthrough/commenting";
import { Places, useChoosing } from "../walkthrough/Places";
import { FromContext } from "../walkthrough/source";
import { useArrival, useKept } from "./kept";

/** The words as the person has them so far. */
interface Words {
  text: string;
  remarks: Record<string, string>;
}

const remarkKey = ({ id }: Remark) => `r-${id}`;

/** The parts of a text as places of a walkthrough: what stands there is the key, and a comment keeps to its version. */
function subjectOf({ versions, title }: OutText, places: { key: string; text: string }[]): Subject {
  const on = { on: "thing", stop: 1, thing: 1, version: versions.length } as const;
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
  tools,
}: {
  one: OutText;
  back: string;
  tools: ComponentChildren;
}) {
  const { id, worksite, author, comments } = one;
  const agent = author.kind === "foreman" ? "the Foreman" : personName(author);
  const version = newest(one);
  const earlier = one.versions.at(-2);
  const open = isWaiting(one);
  const [writing, write] = useKept<Writing | null>(`${id} writing`, null);
  const [editing, setEditing] = useKept<Words | null>(`${id} editing`, null);
  const [shows, setShows] = useKept(`${id} evidence`, false);
  const [compares, setComparing] = useKept(`${id} compares`, true);
  // What went out is shown as it went out.
  const comparing = compares && open;
  const parts = useMemo(() => partsOf(version.text), [version.text]);
  const subject = subjectOf(one, [
    ...parts,
    ...version.remarks.map((remark) => ({ key: remarkKey(remark), text: remark.text })),
  ]);
  const changed = useMemo(
    () =>
      earlier && comparing
        ? partsChanged(partsOf(earlier.text), parts)
        : new Map<string, { was: string }>(),
    [earlier, comparing, parts],
  );

  const wasOf = (remark: Remark) => {
    const old = comparing && earlier?.remarks.find((one) => one.id === remark.id);
    return old && old.text !== remark.text ? old.text : undefined;
  };
  const last = <p class="paper-last">{lastLine(one)}</p>;

  const from = {
    worksite,
    number: id,
    own: {
      keep: (place: About, text: string) => act(id, { do: "comment", place, text }),
      edit: (number: number, text: string) => act(id, { do: "edit_comment", number, text }),
      remove: (number: number) => act(id, { do: "remove_comment", number }),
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
  useArrival(id, root);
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
            onSave={() => act(id, { do: "edit", ...editing })}
            onClose={() => setEditing(null)}
          />
        ) : (
          <Foot
            one={one}
            agent={agent}
            onEdit={() => {
              write(null);
              setEditing({
                text: version.text,
                remarks: Object.fromEntries(version.remarks.map(({ id, text }) => [id, text])),
              });
            }}
          />
        )
      }
    >
      <FromContext.Provider value={from}>
        <CommentingContext.Provider value={commenting}>
          <div class="out" ref={root}>
            <p class="out-to">To {one.to}</p>
            <div class="out-context">
              <Markdown text={one.context} worksite={worksite} />
            </div>
            {earlier && open && (
              <div class="out-again">
                <strong>{version.by === "you" ? "You changed it" : "New version"}</strong>
                <button
                  type="button"
                  class="link"
                  aria-pressed={comparing}
                  onClick={() => setComparing(!comparing)}
                >
                  {comparing ? "Hide what changed" : "Show what changed"}
                </button>
              </div>
            )}
            <article class={open ? "paper open" : "paper"} aria-label="The text">
              <Places subject={subject}>
                {isEditing
                  ? version.text && (
                      <textarea
                        class="paper-edit"
                        aria-label="The text"
                        value={editing.text}
                        onInput={(event) =>
                          setEditing({ ...editing, text: event.currentTarget.value })
                        }
                      />
                    )
                  : parts.map((part, index) => (
                      <PartRow
                        key={part.key}
                        name={part.key}
                        isFirst={index === 0}
                        isPoint={part.isPoint}
                      >
                        <PartText part={part} was={changed.get(part.key)?.was} />
                      </PartRow>
                    ))}
                {version.text && last}
                {version.remarks.map((remark, index) => (
                  <div key={remark.id} class="remark">
                    {remark.path !== version.remarks[index - 1]?.path && <h3>{remark.path}</h3>}
                    <Lines remark={remark} />
                    {remark.answers && (
                      <blockquote class="remark-answers">
                        <strong>{remark.answers.who}</strong>
                        <Markdown text={remark.answers.text} />
                      </blockquote>
                    )}
                    {isEditing ? (
                      <textarea
                        class="paper-edit"
                        aria-label={`At line ${remark.from} of ${remark.path}`}
                        placeholder="Left out"
                        value={editing.remarks[remark.id]}
                        onInput={(event) => {
                          const words = { [remark.id]: event.currentTarget.value };
                          setEditing({ ...editing, remarks: { ...editing.remarks, ...words } });
                        }}
                      />
                    ) : (
                      <PartRow name={remarkKey(remark)} isFirst={!version.text && index === 0}>
                        <PartText
                          part={{ key: remarkKey(remark), text: remark.text, isPoint: false }}
                          was={wasOf(remark)}
                        />
                      </PartRow>
                    )}
                  </div>
                ))}
                {!version.text && last}
              </Places>
            </article>
            {open && !isEditing && <p class="out-hint">Press a part of it to comment.</p>}
            {one.evidence && (
              <details
                class="out-evidence"
                open={shows}
                onToggle={(event) => setShows(event.currentTarget.open)}
              >
                <summary>Supporting evidence</summary>
                <Markdown text={one.evidence} worksite={worksite} />
              </details>
            )}
            <details class="out-command">
              <summary>The command that sends it</summary>
              <pre>
                <code>{one.command}</code>
              </pre>
            </details>
          </div>
        </CommentingContext.Provider>
      </FromContext.Provider>
    </Page>
  );
}

/** The few lines that a remark is about. */
const Lines = ({ remark: { from, code } }: { remark: Remark }) => {
  // A line that was removed has no number now.
  const numbers = code.map((_, index) => {
    const gone = code.slice(0, index).filter((line) => line.startsWith("-")).length;
    return code[index]?.startsWith("-") ? "" : from + index - gone;
  });
  return (
    <div class="lines">
      {code.map((line, index) => (
        <div
          key={index}
          class={`line ${line.startsWith("+") ? "added" : line.startsWith("-") ? "removed" : ""}`}
        >
          <span class="line-number">{numbers[index]}</span>
          <span class="line-sign">{line.slice(0, 1)}</span>
          <code>{coloured(line.slice(1))}</code>
        </div>
      ))}
    </div>
  );
};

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

function PartText({ part, was }: { part: Part; was: string | undefined }) {
  // Without a worksite: a `#12` in it is a number of where it goes, and not a ticket here.
  if (was === undefined) return <Markdown text={part.text} />;
  const changes = <Changes was={was} now={part.text} />;
  if (!part.isPoint) return changes;
  return (
    <ul class="changed-point">
      <li>{changes}</li>
    </ul>
  );
}

function EditFoot({ onSave, onClose }: { onSave: () => Promise<void>; onClose: () => void }) {
  const { sending, failure, send } = useSending(onSave, onClose);
  return (
    <div class="out-foot">
      <Failure message={failure} />
      <div class="buttons">
        <button type="button" class="button strong" disabled={sending} onClick={() => void send()}>
          Save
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
function Foot({ one, agent, onEdit }: { one: OutText; agent: string; onEdit: () => void }) {
  const { id, state } = one;
  const [dropping, setDropping] = useState(false);
  const approve = useSending(() => act(id, { do: "approve" }));
  const back = useSending(() => act(id, { do: "send_back" }));
  const hasComments = unsent(one).length > 0;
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
      );
    case "back":
      return foot(
        <p>
          <strong>Back with {agent}.</strong> The new version comes here.
        </p>,
      );
    case "dropped":
      return foot(
        <p>
          <strong>Not sent.</strong> {agent === "the Foreman" ? "The Foreman" : agent} knows
          {state.why ? `, and why: “${state.why}”` : "."}
        </p>,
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
        {hasComments ? (
          <button
            type="button"
            class="button strong"
            disabled={back.sending}
            onClick={() => void back.send()}
          >
            Send back
          </button>
        ) : (
          <button
            type="button"
            class="button strong"
            disabled={approve.sending}
            onClick={() => void approve.send()}
          >
            {state.is === "failed" ? "Try again" : "Approve and send"}
          </button>
        )}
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
