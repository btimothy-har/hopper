import { queries, useQuery } from "../../data";
import { safeHref } from "../../markdown";
import { pullOrHost } from "../../pulls";
import type { WalkthroughDetail } from "../../wire";

/** Which change it is: its pull requests, or else what its maker calls it. */
export function Shows({ detail: { shows, walkthrough } }: { detail: WalkthroughDetail }) {
  if (!shows) return null;
  if (shows.kind === "work") return <Work {...walkthrough} />;
  return <Named name={shows.name} pulls={shows.pulls} />;
}

/** It is often made before there is a pull request, and the ticket has that as soon as there is. */
function Work({ worksite, ticket }: WalkthroughDetail["walkthrough"]) {
  const { data, error } = useQuery(queries.ticket(worksite, ticket.number));
  if (!data && !error) return null;
  const links = data?.links.filter(({ kind, value }) => kind === "pull" && safeHref(value)) ?? [];
  const pulls = new Set(links.map(({ value }) => value));
  return <Named name="Work in progress" pulls={[...pulls]} />;
}

const Named = ({ name, pulls }: { name: string; pulls: string[] }) => (
  <p class="shows">
    {pulls.length === 0 ? (
      <span title={name}>{name}</span>
    ) : (
      pulls.map((pull) => (
        <a
          key={pull}
          href={safeHref(pull) ?? undefined}
          target="_blank"
          rel="noopener noreferrer"
          title={pull}
        >
          {pullOrHost(pull)}
        </a>
      ))
    )}
  </p>
);
