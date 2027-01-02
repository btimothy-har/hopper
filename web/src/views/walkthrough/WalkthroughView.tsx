import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "preact/hooks";
import { queries, useQuery } from "../../data";
import { cameFrom, go, hrefTo, retreat, type WalkthroughAt } from "../../route";
import { Unread } from "../../ui/bits";
import { FoldIcon } from "../../ui/icons";
import { Loaded } from "../../ui/Loaded";
import { Empty, Page } from "../../ui/Shell";
import type { Stop, Thing, WalkthroughDetail } from "../../wire";
import { AllComments } from "./AllComments";
import { CommentingContext, useCommentingOn } from "./commenting";
import { DiffFiles } from "./DiffFiles";
import { LetteringContext, useLetteringOfStop } from "./letters";
import { Shows } from "./Shows";
import { StopComments } from "./StopComments";
import { StopWords } from "./StopWords";
import { Story, type StoryOf } from "./Story";
import { type From, FromContext, HasDiffContext, WhereContext } from "./source";
import { ThingView } from "./Thing";

/** An agent leads the person through its work, one stop at a time. */
export function WalkthroughView({ worksite, number, stop = 1 }: From & { stop?: WalkthroughAt }) {
  const answer = useQuery(queries.walkthrough(worksite, number));
  const from = useMemo(() => ({ worksite, number }), [worksite, number]);
  // Turning to another stop, or to a newer one, is not leaving.
  const [came] = useState(() => cameFrom("#/walkthroughs/"));
  const ticket = answer.data?.walkthrough.ticket.number;
  const back = came || (ticket ? hrefTo({ view: "ticket", worksite, number: ticket }) : "#/");
  const title = answer.data?.walkthrough.title;
  /** The stop that was read last, which the diff and the comments lead back to. */
  const last = useRef(1);
  if (typeof stop === "number") last.current = stop;

  /** Goes back in the history, so that the browser's own back button does not return here. */
  const backed = (event: MouseEvent) => {
    if (event.button !== 0) return;
    if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
    if (!(event.target instanceof Element && event.target.closest("a.page-back"))) return;
    event.preventDefault();
    retreat(back);
  };

  return (
    <FromContext.Provider value={from}>
      {/* biome-ignore lint/a11y/noStaticElementInteractions: it only changes how the way back inside goes */}
      {/* biome-ignore lint/a11y/useKeyWithClickEvents: a key on a link is a click */}
      <div class="walkthrough" onClick={backed}>
        <Page
          title={title ? `W${number} ${title}` : `W${number}`}
          back={back}
          scrolls={false}
          about={answer.data && <Shows detail={answer.data} />}
          tools={answer.data && <Tabs detail={answer.data} at={stop} last={last.current} />}
        >
          <Loaded answer={answer}>{(detail) => <Opened detail={detail} at={stop} />}</Loaded>
        </Page>
      </div>
    </FromContext.Provider>
  );
}

/** The files that changed. A stop may show one that did not, which is not in the diff. */
const changedIn = ({ changes }: WalkthroughDetail) =>
  changes.filter(({ kind }) => kind !== "unchanged");

/** The stops, all that changed, or all comments. */
function Tabs({
  detail,
  at,
  last,
}: {
  detail: WalkthroughDetail;
  at: WalkthroughAt;
  last: number;
}) {
  const { walkthrough } = detail;
  const { worksite, number, unsent, unread } = walkthrough;
  const turn = (stop: WalkthroughAt) => go({ view: "walkthrough", worksite, number, stop });
  return (
    <div class="tabs">
      <button type="button" aria-pressed={typeof at === "number"} onClick={() => turn(last)}>
        Stops
      </button>
      {changedIn(detail).length > 0 && (
        <button type="button" aria-pressed={at === "diff"} onClick={() => turn("diff")}>
          Diff
        </button>
      )}
      <button type="button" aria-pressed={at === "comments"} onClick={() => turn("comments")}>
        Comments <Count all={unsent} what="not sent" /> <Unread count={unread} what="new" />
      </button>
    </div>
  );
}

const Count = ({ all, what }: { all: number; what: string }) =>
  all > 0 ? (
    <span class="comment-count">
      {all}
      <span class="hidden"> {what}</span>
    </span>
  ) : null;

function Opened({ detail, at }: { detail: WalkthroughDetail; at: WalkthroughAt }) {
  return (
    <CommentingContext.Provider value={useCommentingOn(detail)}>
      <HasDiffContext.Provider value={changedIn(detail).length > 0}>
        {at === "comments" && <AllComments detail={detail} />}
        {at === "diff" && <Diff detail={detail} />}
        {typeof at === "number" && <Stops detail={detail} at={at} />}
      </HasDiffContext.Provider>
    </CommentingContext.Provider>
  );
}

function Stops({ detail, at }: { detail: WalkthroughDetail; at: number }) {
  const { walkthrough, stops } = detail;
  const { worksite, number } = walkthrough;
  const stop = stops[at - 1];
  const before = at > 1 ? at - 1 : undefined;
  const after = at < stops.length ? at + 1 : undefined;
  const hrefOf = (to: number) => hrefTo({ view: "walkthrough", worksite, number, stop: to });
  const [isListing, setListing] = useState(false);
  // biome-ignore lint/correctness/useExhaustiveDependencies: another stop closes the list
  useEffect(() => setListing(false), [at]);

  // Before the paint, or a second press right after the first would be for the stop that was left.
  useLayoutEffect(() => {
    const turn = (event: KeyboardEvent) => {
      if (event.metaKey || event.ctrlKey || event.altKey || event.shiftKey) return;
      // Inside of a thing the arrows move along what is too wide, or are a control's own.
      if (event.target instanceof Element && event.target.closest(".stop-things, input, textarea"))
        return;
      const to = { ArrowLeft: before, ArrowRight: after }[event.key];
      if (to) go({ view: "walkthrough", worksite, number, stop: to });
    };
    document.addEventListener("keydown", turn);
    return () => document.removeEventListener("keydown", turn);
  }, [before, after, worksite, number]);

  if (!stop) {
    return (
      <Empty title={`There is no stop ${at} here`}>
        <a href={hrefOf(1)}>Open the first stop</a>
      </Empty>
    );
  }
  const story = {
    detail,
    at,
    hrefOf,
    onChoose: () => setListing(false),
  };
  return (
    <div class={isListing ? "stops listing" : "stops"}>
      <OpenStop key={at} stop={stop} number={at} story={story} />
      <footer class="stops-foot">
        {before ? (
          <a class="button" href={hrefOf(before)}>
            Back
          </a>
        ) : (
          <span />
        )}
        <button
          type="button"
          class="stops-where"
          aria-expanded={isListing}
          onClick={() => setListing(!isListing)}
        >
          {at} of {stops.length}
          <span class="hidden"> Show all stops</span>
          <FoldIcon />
        </button>
        {after ? (
          <a class="button strong" href={hrefOf(after)}>
            Next
          </a>
        ) : walkthrough.unsent > 0 ? (
          <a
            class="button strong"
            href={hrefTo({ view: "walkthrough", worksite, number, stop: "comments" })}
          >
            Comments
          </a>
        ) : (
          <span />
        )}
      </footer>
    </div>
  );
}

function OpenStop({ stop, number, story }: { stop: Stop; number: number; story: StoryOf }) {
  const { lettering, placeOf, onPoint } = useLetteringOfStop();
  const { worksite } = story.detail.walkthrough;
  return (
    <LetteringContext.Provider value={lettering}>
      <div class="stops-scroll">
        <Story {...story}>
          <StopWords text={stop.words} worksite={worksite} placeOf={placeOf} onPoint={onPoint} />
          <StopComments stop={number} />
        </Story>
        <div class="stop-things">
          {stop.show.map((thing, index) => (
            <ThingIn key={index} stop={number} at={index + 1} thing={thing} />
          ))}
        </div>
      </div>
    </LetteringContext.Provider>
  );
}

function ThingIn({ stop, at, thing }: { stop: number; at: number; thing: Thing }) {
  const where = useMemo(() => ({ stop, thing: at }), [stop, at]);
  return (
    <WhereContext.Provider value={where}>
      <ThingView id={`${stop}/${at}`} thing={thing} />
    </WhereContext.Provider>
  );
}

/** Every file that changed, over the full width. */
function Diff({ detail }: { detail: WalkthroughDetail }) {
  const { worksite, number } = detail.walkthrough;
  const hrefOf = (stop: number) => hrefTo({ view: "walkthrough", worksite, number, stop });
  const files = useMemo(() => changedIn(detail), [detail]);
  if (files.length === 0) {
    return (
      <Empty title="No file changed here">
        <a href={hrefOf(1)}>Open the first stop</a>
      </Empty>
    );
  }
  return (
    <div class="whole-diff">
      <DiffFiles files={files} hrefOf={hrefOf} />
    </div>
  );
}
