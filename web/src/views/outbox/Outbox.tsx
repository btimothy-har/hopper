import { useRef } from "preact/hooks";
import { queries, useQuery } from "../../data";
import { badgeOf, isOver, isWaiting, since } from "../../outbox";
import {
  BOARD,
  cameFrom,
  hrefTo,
  type OpenOutbox,
  type OpenText,
  OUTBOX,
  parseRoute,
  retreat,
} from "../../route";
import { Time, Unread } from "../../ui/bits";
import { BiggerIcon, OutboxIcon, SmallerIcon } from "../../ui/icons";
import { Loaded } from "../../ui/Loaded";
import { PanelEdge } from "../../ui/PanelEdge";
import { Empty, Page } from "../../ui/Shell";
import type { OutboxResponse, OutboxText, TicketNumber, WorksiteKey } from "../../wire";
import { agoWords } from "../../words";
import { WorksiteMark } from "../worksites";
import { keyOf, leave } from "./kept";
import { OneText } from "./OneText";

/** The outbox beside a page. The address alone opens it. */
export function useOutbox(
  shows: OpenOutbox | undefined,
  /** The address of the page with nothing beside it but that. */
  hrefWith: (shows?: OpenOutbox) => string,
) {
  const open = shows !== undefined;
  const text = shows === "list" ? undefined : shows;
  const close = () => retreat(hrefWith());
  return {
    open,
    text,
    hrefOf: ({ worksite, number }: OpenText) => hrefWith({ worksite, number }),
    listHref: hrefWith("list"),
    /** One step out of it: from a text to the list, and from there to the page. */
    upHref: hrefWith(text && "list"),
    toggle: () => {
      if (open) close();
      else location.hash = hrefWith("list");
    },
    close,
  };
}
type Out = ReturnType<typeof useOutbox>;

/** It counts what waits in every worksite, whichever the page is about. */
export function OutboxToggle({ out }: { out: Out }) {
  const waiting = useQuery(queries.outbox()).data?.waiting ?? 0;
  return (
    <button type="button" class="button agents-toggle" aria-pressed={out.open} onClick={out.toggle}>
      <OutboxIcon />
      <span class="agents-word">Outbox</span>
      <Unread count={waiting} what="waiting for you" />
    </button>
  );
}

export function OutboxPanel({ out }: { out: Out }) {
  const answer = useQuery(queries.outbox());
  // What waited since the outbox was opened keeps its place in the list, whatever becomes of it: nothing jumps.
  const placed = useRef(new Set<string>());
  for (const text of answer.data?.texts ?? []) {
    if (isWaiting(text)) placed.current.add(keyOf(text));
  }
  const close = (
    <button type="button" class="page-close" aria-label="Close the outbox" onClick={out.close}>
      ×
    </button>
  );
  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: it only changes where the way back inside leads
    // biome-ignore lint/a11y/useKeyWithClickEvents: a key on a link is a click
    <div
      class="beside agents-panel outbox"
      onClick={(event) => {
        if (!(event.target instanceof Element) || !event.target.closest("a.page-back")) return;
        event.preventDefault();
        retreat(out.listHref);
      }}
    >
      <PanelEdge />
      {out.text ? (
        <OneText
          key={keyOf(out.text)}
          {...out.text}
          back={out.listHref}
          tools={
            <>
              <OpenUp text={out.text} />
              {close}
            </>
          }
        />
      ) : (
        <Page title="Outbox" titled={false} tools={close}>
          <Loaded answer={answer}>
            {(held) => <List held={held} out={out} placed={placed.current} />}
          </Loaded>
        </Page>
      )}
    </div>
  );
}

/** A phone has no use for it: there a text fills the screen already. */
const OpenUp = ({ text }: { text: OpenText }) => (
  <a
    class="button small out-size"
    href={hrefTo({ view: "outbox", ...text })}
    onClick={() => leave(text)}
  >
    <BiggerIcon /> Open up
  </a>
);

/** Where a text on a page of its own goes back to, and the board or the channel that it goes beside. */
function waysBack({ worksite, number }: OpenText): { back: string; side: string } {
  const came = cameFrom(OUTBOX);
  const from = parseRoute(came ?? "");
  const outbox = { worksite, number };
  let side = hrefTo({ ...BOARD, outbox });
  if (from.view === "board") side = hrefTo({ ...from, outbox });
  if (from.view === "channels" && from.conversation !== null) {
    const { ticket: _, ...channel } = from;
    side = hrefTo({ ...channel, outbox });
  }
  return { back: !came || ("outbox" in from && from.outbox) ? side : came, side };
}

/** One text on a page of its own. */
export function OutboxPage({ worksite, number }: OpenText) {
  const text = { worksite, number };
  const { back, side } = waysBack(text);
  const goBack = (event: MouseEvent, href: string) => {
    event.preventDefault();
    leave(text);
    retreat(href);
  };
  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: it only changes where the way back inside leads
    // biome-ignore lint/a11y/useKeyWithClickEvents: a key on a link is a click
    <div
      class="outbox outbox-alone"
      onClick={(event) => {
        if (!(event.target instanceof Element) || !event.target.closest("a.page-back")) return;
        goBack(event, back);
      }}
    >
      <OneText
        key={keyOf(text)}
        {...text}
        back={back}
        titled
        tools={
          <a class="button small out-size" href={side} onClick={(event) => goBack(event, side)}>
            <SmallerIcon /> Back to the side
          </a>
        }
      />
    </div>
  );
}

function List({
  held: { texts, more },
  out,
  placed,
}: {
  held: OutboxResponse;
  out: Out;
  placed: ReadonlySet<string>;
}) {
  const marked = new Set(texts.map(({ worksite }) => worksite)).size > 1;
  const waiting = texts.filter((one) => placed.has(keyOf(one)));
  const others = texts.filter((one) => !placed.has(keyOf(one)));
  const group = (name: string, some: OutboxText[]) =>
    some.length > 0 && (
      <section class="out-group" aria-label={name}>
        <h2>{name}</h2>
        <ul>
          {some.map((one) => (
            <Row key={keyOf(one)} one={one} marked={marked} href={out.hrefOf(one)} />
          ))}
        </ul>
      </section>
    );
  return (
    <div class="out-list">
      {waiting.length === 0 && (
        <Empty title="Nothing waits for you">
          <p>Texts that agents want to send in your name come here first.</p>
        </Empty>
      )}
      {group("Waiting for your yes", waiting)}
      {group(
        "On their way",
        others.filter((one) => !isOver(one)),
      )}
      {group("Done", others.filter(isOver))}
      {more && <p class="quiet">Older ones are on their tickets.</p>}
    </div>
  );
}

function Badge({ one }: { one: OutboxText }) {
  const badge = badgeOf(one);
  return badge && <span class={`state ${badge.look}`}>{badge.words}</span>;
}

function Row({ one, marked, href }: { one: OutboxText; marked: boolean; href: string }) {
  const at = since(one);
  return (
    <li>
      <a class="out-row" href={href}>
        <span class="out-row-head">
          {marked && <WorksiteMark worksite={one.worksite} />}
          <strong>{one.title}</strong>
          <Badge one={one} />
          <span class="quiet">
            <Time at={at}>{agoWords(at)}</Time>
          </span>
        </span>
        <span class="quiet">
          To {one.to} · {one.purpose}
        </span>
      </a>
    </li>
  );
}

/** The texts of a ticket. Nothing where it has none. */
export function TicketTexts({ worksite, ticket }: { worksite: WorksiteKey; ticket: TicketNumber }) {
  const texts = useQuery(queries.ticketTexts(worksite, ticket)).data?.texts ?? [];
  if (texts.length === 0) return null;
  return (
    <section class="children" aria-label="Outbox">
      <ul class="walkthrough-list">
        {texts.map((one) => (
          <li key={one.number}>
            <a href={hrefTo({ view: "outbox", worksite, number: one.number })}>
              <span class="walkthrough-title">
                <span class="walkthrough-number">O{one.number}</span> {one.title}
              </span>
              <span class="walkthrough-time">To {one.to}</span>
              <Badge one={one} />
            </a>
          </li>
        ))}
      </ul>
    </section>
  );
}
