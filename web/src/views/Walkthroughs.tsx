import { useEffect, useState } from "preact/hooks";
import { type Answer, queries, useQueries, useQuery } from "../data";
import { hrefTo, retreat } from "../route";
import { Time, Unread } from "../ui/bits";
import { WalkthroughsIcon } from "../ui/icons";
import { Loaded } from "../ui/Loaded";
import { PanelEdge } from "../ui/PanelEdge";
import { Page } from "../ui/Shell";
import type {
  TicketNumber,
  Walkthrough,
  WalkthroughsResponse,
  Worksite,
  WorksiteKey,
} from "../wire";
import { fullTime, personName } from "../words";
import { WorksiteMark } from "./worksites";

// Where walkthroughs are found: with their ticket, and in a panel beside the board.

const hrefOf = ({ worksite, number }: Walkthrough) =>
  hrefTo({ view: "walkthrough", worksite, number });

/** What a ticket has, the newest first. Nothing where it has none. */
export function TicketWalkthroughs({
  worksite,
  ticket,
}: {
  worksite: WorksiteKey;
  ticket: TicketNumber;
}) {
  const answer = useQuery(queries.walkthroughs({ worksite, ticket }));
  const [newest, ...older] = answer.data?.walkthroughs ?? [];
  if (!newest) return null;
  return (
    <section class="children" aria-label="Walkthroughs">
      <ul>
        <TicketLine walkthrough={newest} />
      </ul>
      {older.length > 0 && (
        <details class="ticket-more">
          <summary>Older walkthroughs</summary>
          <ul>
            {older.map((one) => (
              <TicketLine key={one.number} walkthrough={one} />
            ))}
          </ul>
        </details>
      )}
    </section>
  );
}

const TicketLine = ({ walkthrough }: { walkthrough: Walkthrough }) => (
  <li class="ticket-walkthrough">
    <WalkthroughsIcon />
    <a href={hrefOf(walkthrough)}>
      W{walkthrough.number} {walkthrough.title}
    </a>
    <Unread count={walkthrough.unread} what="new comments" />
  </li>
);

/** Opens the panel, and closes it. */
export const WalkthroughsToggle = ({
  isOpen,
  open,
  close,
}: {
  isOpen: boolean;
  /** The address of the board with the panel, and without it. */
  open: string;
  close: string;
}) => (
  <button
    type="button"
    class="button agents-toggle"
    aria-pressed={isOpen}
    onClick={() => {
      if (isOpen) retreat(close);
      else location.hash = open;
    }}
  >
    <WalkthroughsIcon />
    <span class="agents-word">Walkthroughs</span>
  </button>
);

/** How long after the last key the server is asked. */
const PAUSE = 200;

/** All walkthroughs of these worksites, with a search. On a phone it takes the whole screen. */
export function WalkthroughsPanel({ worksites, close }: { worksites: Worksite[]; close: string }) {
  const [words, setWords] = useState("");
  const [search, setSearch] = useState("");
  useEffect(() => {
    const later = setTimeout(() => setSearch(words.trim()), PAUSE);
    return () => clearTimeout(later);
  }, [words]);
  return (
    <div class="beside agents-panel">
      <PanelEdge />
      <Page
        title="Walkthroughs"
        tools={
          <button
            type="button"
            class="page-close"
            aria-label="Close the walkthroughs"
            onClick={() => retreat(close)}
          >
            ×
          </button>
        }
      >
        <div class="sidebar">
          <input
            type="search"
            class="walkthroughs-search"
            aria-label="Search the walkthroughs"
            placeholder="Search"
            value={words}
            onInput={(event) => setWords(event.currentTarget.value)}
          />
          <Found worksites={worksites} search={search} />
        </div>
      </Page>
    </div>
  );
}

/** What each worksite has. One that has none is left out. */
function Found({ worksites, search }: { worksites: Worksite[]; search: string }) {
  const answers = useQueries(
    worksites.map(({ key }) => queries.walkthroughs({ worksite: key, search })),
  );
  const isEmpty = ({ data, error }: Answer<WalkthroughsResponse>) =>
    !error && data?.walkthroughs.length === 0;
  if (answers.every(isEmpty)) {
    return <p class="walkthroughs-none">{search ? "Nothing found" : "No walkthroughs yet"}</p>;
  }
  // Before a worksite has answered, its name would only come and go.
  if (answers.every(({ data, error }) => !data && !error)) return <p class="loading">Loading…</p>;
  return (
    <>
      {worksites.map((one, index) => {
        const answer = answers[index];
        if (!answer || isEmpty(answer) || (!answer.data && !answer.error)) return null;
        return <OfWorksite key={one.key} worksite={one} answer={answer} />;
      })}
    </>
  );
}

function OfWorksite({
  worksite,
  answer,
}: {
  worksite: Worksite;
  answer: Answer<WalkthroughsResponse>;
}) {
  return (
    <section class="worksite-group" aria-label={worksite.label}>
      <header>
        <h2>
          <WorksiteMark worksite={worksite.key} size="large" />
        </h2>
      </header>
      <Loaded answer={answer}>
        {({ walkthroughs, more }) => (
          <>
            <ul>
              {walkthroughs.map((one) => (
                <PanelLine key={one.number} walkthrough={one} />
              ))}
            </ul>
            {more && <p class="quiet">There are more. Search for the one that you want.</p>}
          </>
        )}
      </Loaded>
    </section>
  );
}

const PanelLine = ({ walkthrough }: { walkthrough: Walkthrough }) => {
  const { number, title, ticket, author, at, newer } = walkthrough;
  return (
    <li>
      <a href={hrefOf(walkthrough)} class="row">
        <span class="row-name">
          <span class="quiet">W{number}</span> {title}
          <span class="row-more row-whole quiet">
            #{ticket.number} {ticket.title}
          </span>
          <span class="row-more quiet">
            {personName(author)}, <Time at={at}>{fullTime(at)}</Time>
            {newer !== null && `, older than W${newer}`}
          </span>
        </span>
        <Unread count={walkthrough.unread} what="new comments" />
      </a>
    </li>
  );
};
