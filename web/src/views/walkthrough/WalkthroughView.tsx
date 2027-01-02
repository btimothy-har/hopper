import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "preact/hooks";
import { queries, useQuery } from "../../data";
import { cameFrom, go, hrefTo, retreat, type StopAt, type WalkthroughAt } from "../../route";
import { Unread } from "../../ui/bits";
import { FoldIcon } from "../../ui/icons";
import { Loaded } from "../../ui/Loaded";
import { Empty, Page } from "../../ui/Shell";
import type { ChangedFile, Stop, Thing, WalkthroughDetail } from "../../wire";
import { AllComments } from "./AllComments";
import { CommentingContext, useCommentingOn } from "./commenting";
import { DiffFiles } from "./DiffFiles";
import { LetteringContext, useLetteringOfStop } from "./letters";
import { StopComments } from "./StopComments";
import { StopWords } from "./StopWords";
import { Story, type StoryOf } from "./Story";
import { type From, FromContext, WhereContext } from "./source";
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
  /** The stop that was read last, which the comments lead back to. */
  const last = useRef<StopAt>(1);
  if (stop !== "comments") last.current = stop;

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
          tools={
            answer.data && (
              <Tabs detail={answer.data} isOnComments={stop === "comments"} last={last.current} />
            )
          }
        >
          <Loaded answer={answer}>{(detail) => <Opened detail={detail} at={stop} />}</Loaded>
        </Page>
      </div>
    </FromContext.Provider>
  );
}

/** The stops, or all comments. */
function Tabs({
  detail: { walkthrough },
  isOnComments,
  last,
}: {
  detail: WalkthroughDetail;
  isOnComments: boolean;
  last: StopAt;
}) {
  const { worksite, number, unsent, unread } = walkthrough;
  const turn = (stop: WalkthroughAt) => go({ view: "walkthrough", worksite, number, stop });
  return (
    <div class="tabs">
      <button type="button" aria-pressed={!isOnComments} onClick={() => turn(last)}>
        Stops
      </button>
      <button type="button" aria-pressed={isOnComments} onClick={() => turn("comments")}>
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
      {at === "comments" ? <AllComments detail={detail} /> : <Stops detail={detail} at={at} />}
    </CommentingContext.Provider>
  );
}

function Stops({ detail, at }: { detail: WalkthroughDetail; at: StopAt }) {
  const { walkthrough, stops, changes } = detail;
  const { worksite, number } = walkthrough;
  // A stop may show a file that did not change, which is not in the diff.
  const changed = useMemo(() => changes.filter(({ kind }) => kind !== "unchanged"), [changes]);
  const order: StopAt[] = stops.map((_, index) => index + 1);
  if (changed.length > 0) order.push("diff");
  const index = order.indexOf(at);
  const before = order[index - 1];
  const after = order[index + 1];

  const hrefOf = (to: StopAt) => hrefTo({ view: "walkthrough", worksite, number, stop: to });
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

  const stop = at === "diff" ? null : stops[at - 1];
  if (index < 0) {
    return (
      <Empty title={at === "diff" ? "No file changed here" : `There is no stop ${at} here`}>
        <a href={hrefOf(1)}>Open the first stop</a>
      </Empty>
    );
  }
  const story = {
    detail,
    at,
    hasDiff: changed.length > 0,
    hrefOf,
    onChoose: () => setListing(false),
  };
  return (
    <div class={isListing ? "stops listing" : "stops"}>
      {stop && at !== "diff" ? (
        <OpenStop key={at} stop={stop} number={at} story={story} />
      ) : (
        <OpenDiff files={changed} story={story} />
      )}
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
          {at === "diff" ? "Diff" : `${at} of ${stops.length}`}
          <span class="hidden"> Show all stops</span>
          <FoldIcon />
        </button>
        {after ? (
          <a class="button strong" href={hrefOf(after)}>
            {after === "diff" ? "Diff" : "Next"}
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

function OpenDiff({ files, story }: { files: ChangedFile[]; story: StoryOf }) {
  const rest = files.filter(({ stop }) => stop === null).length;
  const said = { 0: "Every file that changed is in a stop.", 1: "One file isn't in any stop." }[
    rest
  ];
  return (
    <div class="stops-scroll">
      <Story {...story}>
        <p class="stop-words">{said ?? `${rest} files aren't in any stop.`}</p>
      </Story>
      <div class="stop-things">
        <DiffFiles files={files} hrefOf={story.hrefOf} />
      </div>
    </div>
  );
}
