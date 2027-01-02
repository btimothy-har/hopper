import { useEffect, useMemo, useRef, useState } from "preact/hooks";
import { queries, useQuery } from "../../data";
import { cameFrom, go, hrefTo } from "../../route";
import { FoldIcon } from "../../ui/icons";
import { Loaded } from "../../ui/Loaded";
import { Empty, Page } from "../../ui/Shell";
import type { Stop, WalkthroughDetail } from "../../wire";
import { personName } from "../../words";
import { LetteringContext, useLetteringOfStop } from "./letters";
import { StopWords } from "./StopWords";
import { type From, FromContext } from "./source";
import { ThingView } from "./Thing";

/** An agent leads the person through its work, one stop at a time. */
export function WalkthroughView({ worksite, number, stop = 1 }: From & { stop?: number }) {
  const answer = useQuery(queries.walkthrough(worksite, number));
  const from = useMemo(() => ({ worksite, number }), [worksite, number]);
  // Where it was opened from. Turning to another stop is not leaving, also where the browser loads the page again.
  const [came] = useState(cameFrom);
  const ticket = answer.data?.walkthrough.ticket.number;
  const home = ticket ? hrefTo({ view: "ticket", worksite, number: ticket }) : "#/";
  const title = answer.data?.walkthrough.title ?? `W${number}`;
  return (
    <FromContext.Provider value={from}>
      <div class="walkthrough">
        <Page
          title={title}
          back={came && !came.startsWith("#/walkthroughs/") ? came : home}
          scrolls={false}
        >
          <Loaded answer={answer}>{(detail) => <Stops detail={detail} at={stop} />}</Loaded>
        </Page>
      </div>
    </FromContext.Provider>
  );
}

function Stops({ detail, at }: { detail: WalkthroughDetail; at: number }) {
  const { walkthrough, stops } = detail;
  const { worksite, number } = walkthrough;
  const stop = stops[at - 1];
  const hrefOf = (to: number) => hrefTo({ view: "walkthrough", worksite, number, stop: to });
  const [isListing, setListing] = useState(false);
  // biome-ignore lint/correctness/useExhaustiveDependencies: another stop closes the list
  useEffect(() => setListing(false), [at]);

  useEffect(() => {
    const turn = (event: KeyboardEvent) => {
      if (event.metaKey || event.ctrlKey || event.altKey || event.shiftKey) return;
      // Inside of a thing the arrows move along what is too wide, or are a control's own.
      if (event.target instanceof Element && event.target.closest(".stop-things, input, textarea"))
        return;
      const to = at + (event.key === "ArrowRight" ? 1 : event.key === "ArrowLeft" ? -1 : 0);
      if (to !== at && to >= 1 && to <= stops.length) {
        go({ view: "walkthrough", worksite, number, stop: to });
      }
    };
    document.addEventListener("keydown", turn);
    return () => document.removeEventListener("keydown", turn);
  }, [at, stops.length, worksite, number]);

  if (!stop) {
    return (
      <Empty title={`There is no stop ${at} here`}>
        <a href={hrefOf(1)}>Open the first one</a>
      </Empty>
    );
  }
  return (
    <div class={isListing ? "stops listing" : "stops"}>
      <OpenStop
        key={at}
        detail={detail}
        at={at}
        stop={stop}
        hrefOf={hrefOf}
        onChoose={() => setListing(false)}
      />
      <footer class="stops-foot">
        {at > 1 ? (
          <a class="button" href={hrefOf(at - 1)}>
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
          <FoldIcon />
        </button>
        {at < stops.length ? (
          <a class="button strong" href={hrefOf(at + 1)}>
            Next
          </a>
        ) : (
          <span />
        )}
      </footer>
    </div>
  );
}

/** The list of stops with the words of the open one in it, and beside it what they speak of. */
function OpenStop({
  detail: { walkthrough, stops },
  at,
  stop,
  hrefOf,
  onChoose,
}: {
  detail: WalkthroughDetail;
  at: number;
  stop: Stop;
  hrefOf: (stop: number) => string;
  onChoose: () => void;
}) {
  const { lettering, placeOf, onPoint } = useLetteringOfStop();
  const title = useRef<HTMLHeadingElement>(null);
  useEffect(() => {
    // Whoever turned to it from the one before goes on reading here.
    if (document.activeElement?.closest(".stops")) title.current?.focus({ preventScroll: true });
  }, []);
  return (
    <LetteringContext.Provider value={lettering}>
      <div class="stops-scroll">
        <section class="stops-story" aria-label="Stops">
          <p class="stops-about quiet">
            {personName(walkthrough.author)} · {walkthrough.ticket.title}
          </p>
          <ol>
            {stops.map((one, index) => (
              <li key={index} class={one === stop ? "open" : undefined}>
                <a
                  class="stop-title"
                  href={hrefOf(index + 1)}
                  aria-current={one === stop ? "step" : undefined}
                  onClick={onChoose}
                >
                  <span class="stop-number">{index + 1}</span>
                  {one === stop ? (
                    <h2 ref={title} tabIndex={-1}>
                      {one.title}
                    </h2>
                  ) : (
                    <span>{one.title}</span>
                  )}
                </a>
                {one === stop && (
                  <StopWords
                    text={one.words}
                    worksite={walkthrough.worksite}
                    placeOf={placeOf}
                    onPoint={onPoint}
                  />
                )}
              </li>
            ))}
          </ol>
        </section>
        <div class="stop-things">
          {stop.show.map((thing, index) => (
            <ThingView key={index} id={`${at}/${index}`} thing={thing} />
          ))}
        </div>
      </div>
    </LetteringContext.Provider>
  );
}
