import { queries, useQuery } from "../../data";
import { safeHref } from "../../markdown";
import { pullOrHost } from "../../pulls";
import type { WalkthroughDetail } from "../../wire";

/** The pull requests of the change that it shows, if there are any. */
export function Shows({ detail: { shows, walkthrough } }: { detail: WalkthroughDetail }) {
  if (!shows) return null;
  return shows.kind === "work" ? <OfTicket {...walkthrough} /> : <Pulls all={shows.pulls} />;
}

/** Work in progress is often shown before there is a pull request, and the ticket has that as soon as there is. */
function OfTicket({ worksite, ticket }: WalkthroughDetail["walkthrough"]) {
  const { data } = useQuery(queries.ticket(worksite, ticket.number));
  const links = data?.links.filter(({ kind, value }) => kind === "pull" && safeHref(value)) ?? [];
  return <Pulls all={[...new Set(links.map(({ value }) => value))]} />;
}

const Pulls = ({ all }: { all: string[] }) =>
  all.length > 0 ? (
    <p class="shows">
      {all.map((pull) => (
        <a
          key={pull}
          href={safeHref(pull) ?? undefined}
          target="_blank"
          rel="noopener noreferrer"
          title={pull}
        >
          {pullOrHost(pull)}
        </a>
      ))}
    </p>
  ) : null;
