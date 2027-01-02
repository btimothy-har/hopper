import { useEffect, useState } from "preact/hooks";
import { queries, useQuery } from "../data";
import { hrefTo } from "../route";
import { Time, Unread } from "../ui/bits";
import { WalkthroughsIcon } from "../ui/icons";
import { Page } from "../ui/Shell";
import type { TicketNumber, Walkthrough, WorksiteKey } from "../wire";
import { fullTime, personName } from "../words";
import { ByWorksite, WorksiteMark } from "./worksites";

// Where walkthroughs are found: with their ticket, and in a section of their own.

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
  const answer = useQuery(queries.ticketWalkthroughs(worksite, ticket));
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

/** How long after the last key the server is asked. */
const PAUSE = 200;

/** All walkthroughs by worksite, with a search over every one. */
export function WalkthroughsView() {
  const [words, setWords] = useState("");
  const [search, setSearch] = useState("");
  useEffect(() => {
    const later = setTimeout(() => setSearch(words.trim()), PAUSE);
    return () => clearTimeout(later);
  }, [words]);
  const answer = useQuery(queries.walkthroughs(search));
  return (
    <Page title="Walkthroughs">
      <div class="sidebar walkthroughs">
        <input
          type="search"
          class="walkthroughs-search"
          aria-label="Search the walkthroughs"
          placeholder="Search"
          value={words}
          onInput={(event) => setWords(event.currentTarget.value)}
        />
        {answer.data?.walkthroughs.length === 0 && (
          <p class="walkthroughs-none">{search ? "Nothing found" : "No walkthroughs yet"}</p>
        )}
        <ByWorksite answer={answer}>
          {({ key, label }, { walkthroughs }) => {
            const own = walkthroughs.filter(({ worksite }) => worksite === key);
            if (own.length === 0) return null;
            return (
              <section key={key} class="worksite-group" aria-label={label}>
                <header>
                  <h2>
                    <WorksiteMark worksite={key} size="large" />
                  </h2>
                </header>
                <ul>
                  {/* What was looked for is never folded away. */}
                  {(search ? own.map((one) => [one]) : byTicket(own)).map((all) => (
                    <OfTicket key={all[0]?.number} all={all} />
                  ))}
                </ul>
              </section>
            );
          }}
        </ByWorksite>
        {answer.data?.more && (
          <p class="quiet">There are more. Search for the one that you want.</p>
        )}
      </div>
    </Page>
  );
}

/** Each ticket's own, in the order in which the first of each stands. */
function byTicket(all: Walkthrough[]): Walkthrough[][] {
  const groups = new Map<TicketNumber, Walkthrough[]>();
  for (const one of all) {
    groups.set(one.ticket.number, [...(groups.get(one.ticket.number) ?? []), one]);
  }
  return [...groups.values()];
}

/** The newest one of a ticket, with the older ones folded under it. */
function OfTicket({ all: [newest, ...older] }: { all: Walkthrough[] }) {
  if (!newest) return null;
  return (
    <li>
      <Row walkthrough={newest} />
      {older.length > 0 && (
        <details class="ticket-more">
          <summary>
            Older walkthroughs <Unread count={older.reduce((sum, { unread }) => sum + unread, 0)} />
          </summary>
          <ul>
            {older.map((one) => (
              <li key={one.number}>
                <Row walkthrough={one} />
              </li>
            ))}
          </ul>
        </details>
      )}
    </li>
  );
}

const Row = ({ walkthrough }: { walkthrough: Walkthrough }) => {
  const { number, title, ticket, author, at, newer, unread } = walkthrough;
  return (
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
      <Unread count={unread} />
    </a>
  );
};
