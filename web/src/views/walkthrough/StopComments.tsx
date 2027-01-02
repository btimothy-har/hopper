import { useMemo } from "preact/hooks";
import { placeComments, stopSubject } from "../../walkthrough/comments";
import { CommentButton, CommentCard, NewComment } from "./Comments";
import { useCommenting } from "./commenting";

/** The comments on a stop as a whole, under its words. */
export function StopComments({ stop }: { stop: number }) {
  const { comments, writing } = useCommenting();
  const subject = useMemo(() => stopSubject(stop), [stop]);
  return (
    <div class="stop-comments">
      {placeComments(subject, comments).whole.map((comment) => (
        <CommentCard key={comment.number} comment={comment} />
      ))}
      {writing?.slot === subject.slot ? (
        <NewComment subject={subject} />
      ) : (
        <CommentButton subject={subject} />
      )}
    </div>
  );
}
