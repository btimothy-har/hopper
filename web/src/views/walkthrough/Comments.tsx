import type { ComponentChildren } from "preact";
import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import { editComment, keepComment, removeComment } from "../../data/comments";
import { newKey, saveDraft, useDraft } from "../../drafts";
import { Markdown } from "../../markdown";
import { ActionButton, Failure, useSending } from "../../ui/Dialog";
import type { Subject } from "../../walkthrough/comments";
import type { Comment } from "../../wire";
import { personName } from "../../words";
import { hasWords, NEW_COMMENT, useCommenting } from "./commenting";
import { light } from "./letters";
import { useFrom } from "./source";

/** How long something new is on the screen before it counts as read. */
const READING = 1500;

/** Where a comment is written. What is typed is a draft, which is there again after turning to something else. */
function Editor({
  draft: name,
  label,
  head,
  isFocused = true,
  about,
  onKeep,
  now,
  asks,
  onClose,
}: {
  draft: string;
  label: string;
  head?: ComponentChildren;
  isFocused?: boolean;
  /** What it is about. The same words about something else are another comment. */
  about: string;
  onKeep: (text: string, key: string) => Promise<void>;
  /** Another button, which also sends all that wait. */
  now?: { name: string; run: () => Promise<void> } | undefined;
  asks?: string | undefined;
  onClose: () => void;
}) {
  const [draft, setDraft] = useDraft(name);
  const field = useRef<HTMLTextAreaElement>(null);
  const form = useRef<HTMLFormElement>(null);
  // Trying the same again carries the same key, so that one whose answer got lost is not kept twice.
  const tried = useRef({ what: "", key: "" });
  const isNow = useRef(false);
  const text = draft.text.trim();
  const { sending, failure, send } = useSending(async () => {
    const what = `${about} ${text}`;
    if (tried.current.what !== what) tried.current = { what, key: newKey() };
    await onKeep(text, tried.current.key);
    setDraft({ text: "" });
    if (isNow.current) await now?.run();
  }, onClose);
  const close = () => {
    setDraft({ text: "" });
    onClose();
  };

  // biome-ignore lint/correctness/useExhaustiveDependencies: once, when it opens
  useLayoutEffect(() => {
    const opener = document.activeElement;
    const { current: opened } = form;
    if (isFocused) {
      field.current?.focus({ preventScroll: true });
      field.current?.setSelectionRange(draft.text.length, draft.text.length);
    }
    opened?.scrollIntoView({ block: "nearest" });
    return () => {
      // Whoever uses the keyboard goes on from where they were.
      if (!opened?.contains(document.activeElement)) return;
      if (opener instanceof HTMLElement) opener.focus({ preventScroll: true });
    };
  }, []);

  return (
    <form
      ref={form}
      class="comment-editor"
      onSubmit={(event) => {
        event.preventDefault();
        if (text) void send();
      }}
    >
      {head}
      <textarea
        ref={field}
        aria-label={label}
        placeholder={asks}
        rows={2}
        value={draft.text}
        readOnly={sending}
        onInput={({ currentTarget }) => setDraft({ text: currentTarget.value })}
        onKeyDown={(event) => {
          // What was written is dropped by the button alone.
          if (event.key === "Escape" && !text) close();
          if (event.key !== "Enter" || !(event.metaKey || event.ctrlKey)) return;
          event.preventDefault();
          if (text) void send();
        }}
      />
      <Failure message={failure} />
      <div class="buttons">
        {now && (
          <button
            type="button"
            class="button small strong"
            disabled={sending || !text}
            onClick={() => {
              isNow.current = true;
              void send();
            }}
          >
            {now.name}
          </button>
        )}
        <button
          type="submit"
          class={now ? "button small" : "button small strong"}
          disabled={sending || !text}
          onClick={() => {
            isNow.current = false;
          }}
        >
          {now ? "Keep, I have more" : "Save"}
        </button>
        <button type="button" class="button small" disabled={sending} onClick={close}>
          Cancel
        </button>
      </div>
    </form>
  );
}

/** Where the new comment is written. */
export function NewComment({
  subject,
  head,
  isFocused = true,
}: {
  subject: Subject;
  head?: ComponentChildren;
  isFocused?: boolean;
}) {
  const { worksite, number, own } = useFrom();
  const { writing, write, draftOf } = useCommenting();
  if (!writing) return null;
  const { about } = writing;
  return (
    <Editor
      draft={draftOf(NEW_COMMENT)}
      label={`Comment on ${subject.name}`}
      head={head}
      isFocused={isFocused}
      about={JSON.stringify(about)}
      now={own?.now}
      asks={own?.asks}
      onKeep={(text, key) =>
        own ? own.keep(about, text) : keepComment(worksite, number, { place: about, text, key })
      }
      onClose={() => write(null)}
    />
  );
}

export const CommentButton = ({
  subject: { slot, name, whole },
  onPress,
}: {
  subject: Subject;
  onPress?: () => void;
}) => {
  const { write } = useCommenting();
  return (
    <button
      type="button"
      class="button small comment-button"
      aria-label={`Comment on ${name}`}
      onClick={() => {
        onPress?.();
        write({ slot, about: whole, anchor: null });
      }}
    >
      Comment
    </button>
  );
};

/** Tells once that something new was there to be read. */
function useSeen(comment: Comment) {
  const { isNew, see } = useCommenting();
  const said = useRef<HTMLDivElement>(null);
  const isUnread = isNew(comment);
  useEffect(() => {
    const { current: element } = said;
    if (!element || !isUnread) return;
    let timer = 0;
    const observer = new IntersectionObserver(([entry]) => {
      clearTimeout(timer);
      if (entry?.isIntersecting) {
        timer = window.setTimeout(() => {
          if (document.visibilityState === "visible") see(comment.number);
        }, READING);
      }
    });
    observer.observe(element);
    return () => {
      observer.disconnect();
      clearTimeout(timer);
    };
  }, [isUnread, comment.number, see]);
  return { said, isUnread };
}

/** What one person or agent said, with what can be done to it. */
function Said({ comment }: { comment: Comment }) {
  const { worksite, number, own } = useFrom();
  const { draftOf } = useCommenting();
  const { said, isUnread } = useSeen(comment);
  const draft = draftOf(`edit:${comment.number}`);
  const [isEditing, setEditing] = useState(() => hasWords(draft));
  const isWaiting = comment.sent_at === null;
  const isMine = comment.author.kind === "human";
  if (isWaiting && isEditing) {
    return (
      <Editor
        draft={draft}
        label={`Change comment ${comment.number}`}
        about={`${comment.number}`}
        onKeep={(text) =>
          own ? own.edit(comment.number, text) : editComment(worksite, number, comment.number, text)
        }
        onClose={() => setEditing(false)}
      />
    );
  }
  return (
    <div ref={said} class={isMine ? "said" : "said by-agent"}>
      <p class="said-by">
        <strong>{isMine ? "You" : personName(comment.author)}</strong>
        {isWaiting && <span class="state">Not sent</span>}
        {isUnread && <span class="state state-ready">New</span>}
      </p>
      <Markdown text={comment.text} worksite={worksite} />
      {isWaiting && (
        <div class="said-tools">
          <button
            type="button"
            class="link"
            aria-label={`Edit comment ${comment.number}`}
            onClick={() => {
              saveDraft(draft, { text: comment.text });
              setEditing(true);
            }}
          >
            Edit
          </button>
          <ActionButton
            name="Remove"
            label={`Remove comment ${comment.number}`}
            look="link"
            action={() =>
              own ? own.remove(comment.number) : removeComment(worksite, number, comment.number)
            }
          />
        </div>
      )}
    </div>
  );
}

/** A comment with its answers under it. */
export function CommentCard({ comment, where }: { comment: Comment; where?: ComponentChildren }) {
  const { worksite, number, own } = useFrom();
  const { answers, draftOf, sought, seek } = useCommenting();
  const draft = draftOf(`answer:${comment.number}`);
  const [isAnswering, setAnswering] = useState(() => hasWords(draft));
  const card = useRef<HTMLElement>(null);
  const isSought = sought?.number === comment.number;
  useEffect(() => {
    if (!isSought) return;
    const go = () => card.current?.scrollIntoView({ block: "center" });
    go();
    card.current?.focus({ preventScroll: true });
    if (card.current) light(card.current);
    // What is drawn above it a moment later pushes it down.
    const again = setTimeout(() => {
      go();
      seek(null);
    }, 400);
    return () => clearTimeout(again);
  }, [isSought, seek]);
  return (
    <article ref={card} class="comment" aria-label={`Comment ${comment.number}`} tabIndex={-1}>
      {where && <p class="comment-where">{where}</p>}
      <Said comment={comment} />
      {answers.get(comment.number)?.map((one) => (
        <Said key={one.number} comment={one} />
      ))}
      {isAnswering ? (
        <Editor
          draft={draft}
          label={`Answer comment ${comment.number}`}
          about={`${comment.number}`}
          onKeep={(text, key) =>
            keepComment(worksite, number, {
              place: { on: "comment", number: comment.number },
              text,
              key,
            })
          }
          onClose={() => setAnswering(false)}
        />
      ) : (
        !own &&
        comment.sent_at !== null && (
          <div class="said-tools">
            <button
              type="button"
              class="link"
              aria-label={`Answer comment ${comment.number}`}
              onClick={() => setAnswering(true)}
            >
              Answer
            </button>
          </div>
        )
      )}
    </article>
  );
}
