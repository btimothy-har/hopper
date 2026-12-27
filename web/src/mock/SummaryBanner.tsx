// MOCK for ticket #84, never merged. Three layouts of a channel's summary for the person, on made-up data.
//
// The address picks what is shown, before the `#`: ?layout=a|b|c &open=1 &state=writing|quiet &bar=0

import type { ComponentChildren } from "preact";
import { useState } from "preact/hooks";
import { queries, useQuery } from "../data";
import { FoldIcon } from "../ui/icons";
import { usePhone } from "../ui/phone";
import { clock } from "../words";
import { type Point, type Summary, summaryFor } from "./story";

type Layout = "a" | "b" | "c";
type State = "ready" | "writing" | "quiet";
type Part = "waiting" | "recap" | "decided" | "about";

const asked = new URLSearchParams(location.search);
const pick = <T extends string>(name: string, among: readonly T[]): T =>
  among.find((one) => one === asked.get(name)) ?? (among[0] as T);

interface Shown {
  summary: Summary;
  open: boolean;
  setOpen: (open: boolean) => void;
  state: State;
  asOf: string;
  since: number;
  show: (point: Point) => void;
}

export function SummaryBanner({ id, channel }: { id: number; channel: string }) {
  const summary = summaryFor(channel);
  const posts = useQuery(queries.posts(id)).data?.posts ?? [];
  const phone = usePhone();
  const [layout, setLayout] = useState<Layout>(() => pick("layout", ["a", "b", "c"]));
  const [state, setState] = useState<State>(() => pick("state", ["ready", "writing", "quiet"]));
  const [open, setOpen] = useState(asked.get("open") === "1");
  if (!summary) return null;

  const at = posts.findIndex((post) => post.text.includes(summary.asOf));
  const covered = posts[at];
  const shown: Shown = {
    summary: state === "quiet" ? { ...summary, waiting: [] } : summary,
    open,
    setOpen,
    state,
    asOf: covered ? clock(covered.at) : "",
    since: at < 0 ? 0 : posts.length - at - 1,
    show: (point) => {
      // On a phone the open summary would lie over the post that it leads to.
      if (phone) setOpen(false);
      setTimeout(
        () => dispatchEvent(new CustomEvent("mock:show-post", { detail: point.post })),
        50,
      );
    },
  };
  const Body = { a: FourParts, b: Tabs, c: CatchUp }[layout];

  return (
    <>
      {asked.get("bar") !== "0" && (
        <p class="mock-bar">
          Mock:
          {(["a", "b", "c"] as const).map((one) => (
            <button type="button" aria-pressed={one === layout} onClick={() => setLayout(one)}>
              {{ a: "A four parts", b: "B tabs", c: "C catch-up" }[one]}
            </button>
          ))}
          <span aria-hidden="true">|</span>
          {(["ready", "writing", "quiet"] as const).map((one) => (
            <button type="button" aria-pressed={one === state} onClick={() => setState(one)}>
              {{ ready: "ready", writing: "being written", quiet: "nothing waits" }[one]}
            </button>
          ))}
        </p>
      )}
      <section class={`summary summary-${layout}${open ? " is-open" : ""}`} aria-label="Summary">
        <Body {...shown} />
      </section>
    </>
  );
}

const waits = (count: number) => (count ? `${count} waiting on you` : "Nothing waits on you");

function Fresh({ state, asOf, since, short }: Shown & { short?: boolean }) {
  if (state === "writing") {
    return (
      <span class="fresh writing" role="status">
        <span class="spinner" aria-hidden="true" />
        <span class="words">
          {short ? "Writing…" : `Writing a new one. This one is as of ${asOf}.`}
        </span>
      </span>
    );
  }
  return (
    <span class="fresh">
      {`${short ? "as" : "As"} of ${asOf}${since && !short ? ` · ${since} ${since === 1 ? "post" : "posts"} since` : ""}`}
    </span>
  );
}

function Fold({ open, setOpen, children }: Shown & { children: ComponentChildren }) {
  return (
    <button type="button" class="summary-fold" aria-expanded={open} onClick={() => setOpen(!open)}>
      <FoldIcon />
      {children}
    </button>
  );
}

function Points({ points, show, ages }: Shown & { points: Point[]; ages?: boolean }) {
  return (
    <ul class="points">
      {points.map((point) => (
        <li key={point.text}>
          <button type="button" onClick={() => show(point)}>
            <span>
              {point.text}
              {point.was && <span class="quiet"> (was {point.was})</span>}
              {ages && point.when && <span class="quiet when"> {point.when}</span>}
            </span>
            <span class="leads" aria-hidden="true">
              ›
            </span>
          </button>
        </li>
      ))}
    </ul>
  );
}

function Decided({ shown, first }: { shown: Shown; first: number }) {
  const [all, setAll] = useState(false);
  const { decided } = shown.summary;
  return (
    <>
      <Points {...shown} points={all ? decided : decided.slice(0, first)} ages />
      {decided.length > first && (
        <button type="button" class="link more" onClick={() => setAll(!all)}>
          {all ? "Show fewer" : `${decided.length - first} older`}
        </button>
      )}
    </>
  );
}

function Waiting(shown: Shown) {
  const { waiting } = shown.summary;
  if (waiting.length === 0) return <p class="quiet">Nothing waits on you.</p>;
  return <Points {...shown} points={waiting} ages />;
}

/** A: the four parts, each under its name, what waits first. Two columns where there is width. */
function FourParts(shown: Shown) {
  const { summary, open } = shown;
  const count = summary.waiting.length;
  return (
    <>
      <Fold {...shown}>
        <strong class={count ? "waits" : undefined}>{waits(count)}</strong>
        {!open && <span class="headline">{summary.headline}</span>}
        <Fresh {...shown} short={!open || undefined} />
      </Fold>
      {open && (
        <div class="summary-body columns">
          <div>
            <h2>Waiting on you</h2>
            <Waiting {...shown} />
            <h2>Recap</h2>
            <p>{summary.recap}</p>
          </div>
          <div>
            <h2>Decided</h2>
            <Decided shown={shown} first={4} />
            <h2>Context</h2>
            <p>{summary.about}</p>
          </div>
        </div>
      )}
    </>
  );
}

/** B: a row of tabs, one part at a time. The row is the folded banner. */
function Tabs(shown: Shown) {
  const { summary, open, setOpen } = shown;
  const count = summary.waiting.length;
  const [part, setPart] = useState<Part>(() =>
    pick("part", ["waiting", "recap", "decided", "about"]),
  );
  const names: [Part, string][] = [
    ["waiting", count ? `Waiting ${count}` : "Waiting"],
    ["recap", "Recap"],
    ["decided", `Decided ${summary.decided.length}`],
    ["about", "About"],
  ];
  return (
    <>
      <div class="tab-row">
        {names.map(([one, name]) => (
          <button
            type="button"
            class={one === "waiting" && count ? "tab waits" : "tab"}
            aria-expanded={open && part === one}
            onClick={() => {
              setPart(one);
              setOpen(!(open && part === one));
            }}
          >
            {name}
          </button>
        ))}
        <Fresh {...shown} short />
      </div>
      {open && (
        <div class="summary-body">
          {part === "waiting" && <Waiting {...shown} />}
          {part === "recap" && <p>{summary.recap}</p>}
          {part === "decided" && <Decided shown={shown} first={5} />}
          {part === "about" && <p>{summary.about}</p>}
          <p class="stamp">
            <Fresh {...shown} />
          </p>
        </div>
      )}
    </>
  );
}

/** C: what to do, then what happened as points. What changes slowly is one line, and the decisions are folded. */
function CatchUp(shown: Shown) {
  const { summary, open } = shown;
  const [more, setMore] = useState(asked.get("more") === "1");
  const count = summary.waiting.length;
  const first = summary.waiting[0];
  const fresh = summary.decided.filter((point) => point.fresh).length;
  return (
    <>
      <Fold {...shown}>
        {open ? (
          <span class="about-line">{summary.aboutShort}</span>
        ) : (
          <span class="two-lines">
            <span class="top">
              <strong class={count ? "waits" : undefined}>{waits(count)}</strong>
              <Fresh {...shown} short />
            </span>
            <span class="headline">{first ? first.text : summary.headline}</span>
          </span>
        )}
      </Fold>
      {open && (
        <div class="summary-body">
          <h2 class={count ? "waits" : undefined}>Waiting on you</h2>
          <Waiting {...shown} />
          <h2>Since you were last here</h2>
          <Points {...shown} points={summary.since} />
          <button
            type="button"
            class="link more"
            aria-expanded={more}
            onClick={() => setMore(!more)}
          >
            {summary.decided.length} decisions hold{fresh ? `, ${fresh} new` : ""}{" "}
            {more ? "▾" : "▸"}
          </button>
          {more && (
            <>
              <Points {...shown} points={summary.decided} ages />
              <p class="quiet">{summary.about}</p>
            </>
          )}
          <p class="stamp">
            <Fresh {...shown} />
          </p>
        </div>
      )}
    </>
  );
}
