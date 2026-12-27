import type { ComponentChildren } from "preact";
import { useState } from "preact/hooks";
import type { Answer } from "../data";
import { useKept } from "../folded";
import { Time } from "../ui/bits";
import { FoldIcon } from "../ui/icons";
import { usePhone } from "../ui/phone";
import type { ChannelSummary, ChannelSummaryResponse, SummaryPoint } from "../wire";
import { asOf } from "../words";

/** What a channel is about, on top of it, for the person who comes back. A channel without a summary has none. */
export function SummaryBanner({
  id,
  answer,
  onShow,
}: {
  id: number;
  answer: Answer<ChannelSummaryResponse>;
  /** Leads to a post of the channel. */
  onShow: (post: number) => void;
}) {
  const [open, setOpen] = useKept(`hopper:summary-open:${id}`);
  const phone = usePhone();
  const { data, error, retry } = answer;
  if (!data) {
    // Something may wait on the person, so a summary that could not be read is not the same as none.
    return error ? (
      <p class="summary-lost">
        The summary could not be read.{" "}
        <button type="button" class="link" onClick={retry}>
          Read it again
        </button>
      </p>
    ) : null;
  }
  const { summary } = data;
  if (!summary) return null;

  const show = (post: number) => {
    // On a phone an open summary leaves little room for the post that it leads to.
    if (phone) setOpen(false);
    onShow(post);
  };
  return (
    <section class="summary" aria-label="Summary">
      <button
        type="button"
        class="summary-fold"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
      >
        <FoldIcon />
        {open ? <span class="summary-context">{summary.context}</span> : <InShort {...summary} />}
      </button>
      {open && <Whole summary={summary} onShow={show} />}
    </section>
  );
}

function InShort({ context, waiting, as_of }: ChannelSummary) {
  const [first] = waiting;
  return (
    <span class="summary-short">
      <span class="summary-top">
        <strong class={first && "waits"}>
          {first ? `${waiting.length} waiting on you` : "Nothing waits on you"}
        </strong>
        <span class="summary-as-of">
          as of <Time at={as_of}>{asOf(as_of, Date.now()).short}</Time>
        </span>
      </span>
      <span class="summary-first">{first ? first.text : context}</span>
    </span>
  );
}

function Whole({ summary, onShow }: { summary: ChannelSummary; onShow: (post: number) => void }) {
  const { waiting, recap, decided, as_of, posts_since: since } = summary;
  const [unfolded, setUnfolded] = useState(false);
  return (
    <div class="summary-body">
      <Part name="Waiting on you" points={waiting} onShow={onShow}>
        {waiting.length === 0 && <p class="quiet">Nothing waits on you.</p>}
      </Part>
      {recap.length > 0 && <Part name="Recap" points={recap} onShow={onShow} />}
      {decided.length > 0 && (
        <button
          type="button"
          class="link summary-decided"
          aria-expanded={unfolded}
          onClick={() => setUnfolded(!unfolded)}
        >
          {decided.length === 1 ? "1 decision holds" : `${decided.length} decisions hold`}
          <FoldIcon />
        </button>
      )}
      {unfolded && <Points name="Decisions" points={decided} onShow={onShow} />}
      <p class="summary-as-of">
        As of <Time at={as_of}>{asOf(as_of, Date.now()).whole}</Time>
        {since > 0 && ` · ${since} ${since === 1 ? "post" : "posts"} since`}
      </p>
    </div>
  );
}

function Part({
  children,
  ...points
}: {
  name: string;
  points: SummaryPoint[];
  onShow: (post: number) => void;
  children?: ComponentChildren;
}) {
  return (
    <>
      <h2>{points.name}</h2>
      {points.points.length > 0 && <Points {...points} />}
      {children}
    </>
  );
}

function Points({
  name,
  points,
  onShow,
}: {
  name: string;
  points: SummaryPoint[];
  onShow: (post: number) => void;
}) {
  return (
    <ul class="summary-points" aria-label={name}>
      {points.map(({ text, post }) => (
        <li key={`${post} ${text}`}>
          <button type="button" onClick={() => onShow(post)}>
            <span>{text}</span>
            <span class="leads" aria-hidden="true">
              ›
            </span>
          </button>
        </li>
      ))}
    </ul>
  );
}
