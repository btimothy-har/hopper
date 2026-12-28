import type { Answer } from "../data";
import { useKept } from "../folded";
import { Time } from "../ui/bits";
import { FoldIcon } from "../ui/icons";
import type { ChannelSummaryResponse } from "../wire";
import { asOf } from "../words";

/** Where a channel stands, on top of it, for the person who comes back. A channel without a summary has none. */
export function SummaryBanner({
  id,
  answer,
}: {
  id: number;
  answer: Answer<ChannelSummaryResponse>;
}) {
  const [open, setOpen] = useKept(`hopper:summary-open:${id}`);
  const { data, error, retry } = answer;
  if (!data) {
    // A summary that could not be read is not the same as none.
    return error ? (
      <p class="summary-lost">
        The summary could not be read.{" "}
        <button type="button" class="link" onClick={retry}>
          Read it again
        </button>
      </p>
    ) : null;
  }
  if (!data.summary) return null;

  const { text, as_of, posts_since: since } = data.summary;
  const time = asOf(as_of, Date.now());
  return (
    <section class="summary" aria-label="Summary">
      <button
        type="button"
        class="summary-fold"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
      >
        <FoldIcon />
        <span class="summary-short">
          <span class="summary-top">
            <strong>Summary</strong>
            {!open && (
              <span class="summary-as-of">
                as of <Time at={as_of}>{time.short}</Time>
              </span>
            )}
          </span>
          {!open && <span class="summary-first">{text}</span>}
        </span>
      </button>
      {open && (
        <div class="summary-body">
          {text.split("\n\n").map((paragraph) => (
            <p key={paragraph}>{paragraph}</p>
          ))}
          <p class="summary-as-of">
            As of <Time at={as_of}>{time.whole}</Time>
            {since > 0 && ` · ${since} ${since === 1 ? "post" : "posts"} since`}
          </p>
        </div>
      )}
    </section>
  );
}
