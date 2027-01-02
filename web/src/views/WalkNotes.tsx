// A trial, never merged. The person's notes on a walkthrough, where they stand and where they are written.
import type { ComponentChildren } from "preact";
import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import { Markdown } from "../markdown";
import { Toggle } from "../ui/Dialog";
import { usePhone } from "../ui/phone";
import type { Note, Place } from "../walkthrough";
import { type Chosen, useWalking } from "./walking";

const bare = ({ anchor: _, ...place }: Chosen): Place => place;

/** What a place is called without the thing it is in. */
const short = ({ label, first }: Place) => (first ? label.replace(/^.*?, (?=[^,]*$)/, "") : "");

/** Notes on a whole, or with `last` those that end at one place in it. `all` are those on any place in it. */
export function NotesAt({
  on,
  last,
  all = false,
  stretch,
  others,
}: {
  on: string;
  last?: string;
  all?: boolean;
  stretch?: (by: -1 | 1) => void;
  /** The places to choose from, where they do not stand one under the other. */
  others?: { key: string; label: string; place: Place }[];
}) {
  const { kept, writing, write, words } = useWalking();
  const phone = usePhone();
  const fits = (place: Place) => place.on === on && (all || place.last === last);
  const here = writing && fits(writing) ? writing : null;
  const head = here && (
    <>
      {others && others.length > 1 && (
        <select
          class="walk-places"
          aria-label="Where"
          value={here.first ?? ""}
          onChange={({ currentTarget: { value } }) => {
            const found = others.find(({ key }) => key === value);
            if (found) write(found.place);
          }}
        >
          {others.map(({ key, label }) => (
            <option key={key} value={key}>
              {label}
            </option>
          ))}
        </select>
      )}
      {!others && here.first && (
        <div class="walk-range">
          <strong>{short(here)}</strong>
          <button
            type="button"
            class="button small"
            aria-label="One more above"
            onClick={() => stretch?.(-1)}
          >
            + ↑
          </button>
          <button
            type="button"
            class="button small"
            aria-label="One more below"
            onClick={() => stretch?.(1)}
          >
            + ↓
          </button>
        </div>
      )}
    </>
  );
  return (
    <>
      {kept.notes
        .filter(({ place }) => fits(place))
        .map((note) => (
          <NoteCard key={note.id} note={note} where={all && <small>{short(note.place)}</small>} />
        ))}
      {here && (
        <NoteEditor
          text={words.current}
          // The keyboard of a phone would cover what is still to be chosen.
          focused={!(phone && here.first)}
          head={head}
          onWrite={(text) => {
            words.current = text;
          }}
          onKeep={(text) => {
            kept.add(bare(here), text);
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

export function NoteCard({ note, where }: { note: Note; where?: ComponentChildren }) {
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
  const tools = () => {
    if (!sent) {
      return (
        <div class="walk-note-tools">
          {pull && (
            <Toggle on={note.picked} onChange={(picked) => kept.alter(id, { picked })}>
              To GitHub
            </Toggle>
          )}
          <button type="button" class="link" onClick={() => setEditing(true)}>
            Edit
          </button>
          <button type="button" class="link" onClick={() => kept.remove(id)}>
            Remove
          </button>
        </div>
      );
    }
    if (pull || again || talk.length === 0) return null;
    return (
      <div class="walk-note-tools">
        <button type="button" class="link" onClick={() => setAgain(true)}>
          Write again
        </button>
      </div>
    );
  };
  return (
    <div class={note.by ? "walk-note suggested" : "walk-note"} id={`note-${id}`}>
      {where}
      {editing ? (
        <NoteEditor
          text={note.text}
          onKeep={(text) => {
            kept.alter(id, { text });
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
          {tools()}
        </>
      )}
    </div>
  );
}
