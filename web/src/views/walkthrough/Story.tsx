import type { ComponentChildren } from "preact";
import { useEffect, useRef } from "preact/hooks";
import { hrefTo } from "../../route";
import type { WalkthroughDetail } from "../../wire";
import { personName } from "../../words";

export interface StoryOf {
  detail: WalkthroughDetail;
  /** The one that is open, counted from 1. */
  at: number;
  hrefOf: (to: number) => string;
  onChoose: () => void;
}

/** The list of stops, with the words of the open one under its title. */
export function Story({
  detail: { walkthrough, stops },
  at,
  hrefOf,
  onChoose,
  children,
}: StoryOf & { children: ComponentChildren }) {
  const { worksite, newer, ticket, author } = walkthrough;
  const title = useRef<HTMLHeadingElement>(null);
  useEffect(() => {
    // Whoever turned to it from the one before goes on reading here.
    if (document.activeElement?.closest(".stops")) title.current?.focus({ preventScroll: true });
  }, []);
  const entry = (to: number, name: string) => (
    <li key={to} class={to === at ? "open" : undefined}>
      <a
        class="stop-title"
        href={hrefOf(to)}
        aria-current={to === at ? "step" : undefined}
        onClick={onChoose}
      >
        <span class="stop-number">{to}</span>
        {to === at ? (
          <h2 ref={title} tabIndex={-1}>
            {name}
          </h2>
        ) : (
          <span>{name}</span>
        )}
      </a>
      {to === at && children}
    </li>
  );
  return (
    <section class="stops-story" aria-label="Stops">
      {newer !== null && (
        <p class="stops-newer">
          There's a newer one:{" "}
          <a href={hrefTo({ view: "walkthrough", worksite, number: newer })}>W{newer}</a>
        </p>
      )}
      <p class="stops-about quiet">
        {personName(author)} ·{" "}
        <a href={hrefTo({ view: "ticket", worksite, number: ticket.number })} title={ticket.title}>
          #{ticket.number}
        </a>
      </p>
      <ol>{stops.map((stop, index) => entry(index + 1, stop.title))}</ol>
    </section>
  );
}
