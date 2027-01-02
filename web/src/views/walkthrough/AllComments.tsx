import { useMemo } from "preact/hooks";
import { sendComments } from "../../data/comments";
import { hrefTo, type WalkthroughAt } from "../../route";
import { Failure, useSending } from "../../ui/Dialog";
import { Empty } from "../../ui/Shell";
import type { Comment, WalkthroughDetail } from "../../wire";
import { CommentCard } from "./Comments";
import { useCommenting } from "./commenting";

/** Where a comment stands. The diff has every file that changed. */
const stopOf = ({ place }: Comment): WalkthroughAt =>
  (place.on !== "comment" && place.stop) || "diff";

/** Every comment in one list, each with a link to its place. What waits is sent from here. */
export function AllComments({ detail }: { detail: WalkthroughDetail }) {
  const { walkthrough, comments } = detail;
  const { worksite, number, unsent } = walkthrough;
  const { answers, seek } = useCommenting();
  const { sending, failure, send } = useSending(() => sendComments(worksite, number));
  const [waiting, sent] = useMemo(() => {
    const waits = (one: Comment) =>
      [one, ...(answers?.get(one.number) ?? [])].some(({ sent_at }) => sent_at === null);
    const all = comments.filter(({ place }) => place.on !== "comment");
    return [all.filter(waits), all.filter((one) => !waits(one))];
  }, [comments, answers]);

  const list = (name: string, some: Comment[]) =>
    some.length > 0 && (
      <section aria-label={name}>
        <h2>{name}</h2>
        {some.map((comment) => (
          <CommentCard
            key={comment.number}
            comment={comment}
            where={
              <a
                href={hrefTo({ view: "walkthrough", worksite, number, stop: stopOf(comment) })}
                onClick={() => seek(comment)}
              >
                {comment.label}
              </a>
            }
          />
        ))}
      </section>
    );
  return (
    <div class="all-comments">
      <div class="all-comments-list">
        {comments.length === 0 && (
          <Empty title="No comments yet">
            <p>Press a line, a row or a box to comment on it.</p>
          </Empty>
        )}
        {list("Not sent", waiting)}
        {list("Sent", sent)}
      </div>
      {unsent > 0 && (
        <footer class="all-comments-foot">
          <Failure message={failure} />
          <button
            type="button"
            class="button strong"
            disabled={sending}
            onClick={() => void send()}
          >
            {unsent === 1 ? "Send 1 comment" : `Send ${unsent} comments`}
          </button>
        </footer>
      )}
    </div>
  );
}
