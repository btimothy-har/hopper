import { createContext } from "preact";
import { useCallback, useContext, useEffect, useMemo, useRef, useState } from "preact/hooks";
import { readComments } from "../../data/comments";
import { loadDraft, saveDraft, useDraft } from "../../drafts";
import { answersIn, isNew, readThrough, type Subject } from "../../walkthrough/comments";
import type { Place as About, Comment, WalkthroughDetail } from "../../wire";

/** What a new comment will be about, while it is being written. */
export interface Writing {
  /** The subject that it is written in. The same file can be open twice. */
  slot: string;
  about: About;
  /** The key of the place that was pressed first. The next press takes all up to there. */
  anchor: string | null;
}

/** What everything on the page of a walkthrough knows of the comments on it. */
export interface Commenting {
  comments: Comment[];
  answers: ReadonlyMap<number, Comment[]>;
  writing: Writing | null;
  /** Begins a comment there, or takes the one that is being written there. `null` drops it. */
  write: (writing: Writing | null) => void;
  /** The comment that the person wants to be taken to. */
  sought: Comment | null;
  seek: (comment: Comment | null) => void;
  isNew: (comment: Comment) => boolean;
  /** One that is new was on the screen long enough to be read. */
  see: (number: number) => void;
  /** The name of the draft of something that is written here. It outlives the page. */
  draftOf: (what: string) => string;
}

export const CommentingContext = createContext<Commenting | null>(null);

export function useCommenting(): Commenting {
  const commenting = useContext(CommentingContext);
  if (!commenting) throw new Error("A comment is drawn outside of a walkthrough.");
  return commenting;
}

/** Nobody but this page writes it, but what a browser stored can be from before an upgrade. */
function readWriting(text: string): Writing | null {
  try {
    const { slot, about, anchor } = JSON.parse(text) as Partial<Writing>;
    if (typeof slot !== "string" || typeof about?.on !== "string") return null;
    return { slot, about, anchor: typeof anchor === "string" ? anchor : null };
  } catch {
    return null;
  }
}

export const NEW_COMMENT = "new";

export function useCommentingOn(detail: WalkthroughDetail): Commenting {
  const { walkthrough, comments } = detail;
  const { worksite, number, read_through } = walkthrough;
  const draftOf = useCallback(
    (what: string) => `walkthrough:${worksite}:${number}:${what}`,
    [worksite, number],
  );
  const [place, keepPlace] = useDraft(draftOf("place"));
  const writing = useMemo(() => readWriting(place.text), [place.text]);
  const write = useCallback(
    (next: Writing | null) => {
      if (!next) saveDraft(draftOf(NEW_COMMENT), { text: "" });
      keepPlace({ text: next ? JSON.stringify(next) : "" });
    },
    [draftOf, keepPlace],
  );
  const [sought, seek] = useState<Comment | null>(null);
  const answers = useMemo(() => answersIn(comments), [comments]);

  const [seen, setSeen] = useState<ReadonlySet<number>>(new Set());
  const see = useCallback((one: number) => setSeen((all) => new Set([...all, one])), []);
  const told = useRef(0);
  useEffect(() => {
    const through = readThrough(comments, read_through, seen);
    if (through <= Math.max(read_through, told.current)) return;
    told.current = through;
    // Without an answer they are only new again the next time.
    readComments(worksite, number, through).catch(() => {});
  }, [comments, read_through, seen, worksite, number]);

  return useMemo(
    () => ({
      comments,
      answers,
      writing,
      write,
      sought,
      seek,
      isNew: (comment) => isNew(comment, read_through) && !seen.has(comment.number),
      see,
      draftOf,
    }),
    [comments, answers, writing, write, sought, read_through, seen, see, draftOf],
  );
}

/** Whether the person is to be taken to a comment in this subject, or writes one in it. */
export const isWanted = (
  { sought, writing }: Pick<Commenting, "sought" | "writing">,
  subject: Pick<Subject, "slot" | "has">,
) => writing?.slot === subject.slot || (sought !== null && subject.has(sought.place));

export const hasWords = (draft: string) => loadDraft(draft).text.trim() !== "";
