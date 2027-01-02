import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import { queries, useQuery } from "../data";
import { hrefTo } from "../route";
import { Time, Unread } from "../ui/bits";
import { Page } from "../ui/Shell";
import type { TicketNumber, Walkthrough, WorksiteKey } from "../wire";
import { fullTime } from "../words";
import { ByWorksite, WorksiteMark } from "./worksites";

// Where walkthroughs are found: with their ticket, and in a section of their own.

/** How many are shown before one asks for more. */
const SHOWN = 5;

/** The newest first, of one worksite or one ticket. What was looked for is all shown. */
function WalkthroughList({ all, isSearch = false }: { all: Walkthrough[]; isSearch?: boolean }) {
  const [asked, setAsked] = useState(false);
  const list = useRef<HTMLUListElement>(null);
  useLayoutEffect(() => {
    // The button is gone, so the keyboard goes on with what came in its place.
    if (asked) list.current?.children[SHOWN]?.querySelector("a")?.focus();
  }, [asked]);
  const shown = asked || isSearch ? all : all.slice(0, SHOWN);
  const hidden = all.slice(shown.length);
  return (
    <>
      <ul ref={list} class="walkthrough-list">
        {shown.map(({ worksite, number, title, at, unread }) => (
          <li key={number}>
            <a href={hrefTo({ view: "walkthrough", worksite, number })}>
              <span class="walkthrough-title">
                <span class="walkthrough-number">W{number}</span> {title}
              </span>
              <span class="walkthrough-time">
                <Time at={at}>{fullTime(at)}</Time>
              </span>
              <Unread count={unread} what="new comments" />
            </a>
          </li>
        ))}
      </ul>
      {hidden.length > 0 && (
        <button type="button" class="link walkthroughs-more" onClick={() => setAsked(true)}>
          View more{" "}
          <Unread count={hidden.reduce((sum, { unread }) => sum + unread, 0)} what="new comments" />
        </button>
      )}
    </>
  );
}

/** What a ticket has. Nothing where it has none. */
export function TicketWalkthroughs({
  worksite,
  ticket,
}: {
  worksite: WorksiteKey;
  ticket: TicketNumber;
}) {
  const answer = useQuery(queries.ticketWalkthroughs(worksite, ticket));
  const all = answer.data?.walkthroughs ?? [];
  if (all.length === 0) return null;
  return (
    <section class="children" aria-label="Walkthroughs">
      <WalkthroughList all={all} />
    </section>
  );
}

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
                <WalkthroughList all={own} isSearch={search !== ""} />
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
