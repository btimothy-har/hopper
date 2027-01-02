import { useCallback, useMemo } from "preact/hooks";
import { editTextComment, keepTextComment, removeTextComment } from "../../data/outbox";
import { isOpen } from "../../outbox";
import type { Written } from "../../walkthrough/comments";
import type { OutboxDetail, TextComment } from "../../wire";
import { type Commenting, useWriting } from "../walkthrough/commenting";

const written = ({ place, version, ...comment }: TextComment): Written => ({
  ...comment,
  author: { kind: "human" },
  place: { ...place, version },
});

/** Commenting on a text, with the same parts as on a walkthrough. Only the person writes here. */
export function useCommentingOnText({ text, comments }: OutboxDetail): Commenting {
  const { worksite, number } = text;
  const open = isOpen(text.standing.stage);
  const draftOf = useCallback(
    (what: string) => `outbox:${worksite}:${number}:${what}`,
    [worksite, number],
  );
  const [writing, write] = useWriting(draftOf);
  return useMemo(
    () => ({
      worksite,
      comments: comments.map(written),
      answers: null,
      // What was begun waits, where the text came back from being sent.
      writing: open ? writing : null,
      write: (next) => {
        if (open || next === null) write(next);
      },
      sought: null,
      seek: () => {},
      isNew: () => false,
      see: () => {},
      draftOf,
      keep: async (about, text, key) => {
        if (about.on !== "text" && about.on !== "remark") {
          throw new Error("That place is not in a text.");
        }
        const { version, ...place } = about;
        await keepTextComment(worksite, number, { version, place, text, key });
      },
      edit: (one, text) => editTextComment(worksite, number, one, text),
      remove: (one) => removeTextComment(worksite, number, one),
    }),
    [worksite, number, comments, open, writing, write, draftOf],
  );
}
