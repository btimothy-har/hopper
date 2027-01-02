import type { ComponentChildren } from "preact";
import { useRef } from "preact/hooks";
import { useQuery } from "../../data";
import { isOver, isWaiting, newest, type OutText, outbox } from "../../outbox";
import { BOARD, cameFrom, hrefTo, type OpenOutbox, retreat } from "../../route";
import { Time, Unread } from "../../ui/bits";
import { BiggerIcon, OutboxIcon, SmallerIcon } from "../../ui/icons";
import { Loaded } from "../../ui/Loaded";
import { PanelEdge } from "../../ui/PanelEdge";
import { Empty, Page } from "../../ui/Shell";
import { personName } from "../../words";
import { WorksiteMark } from "../worksites";
import { leave } from "./kept";
import { OneText } from "./OneText";

type HrefWith = (shows?: OpenOutbox) => string;

/** The outbox beside a page. The address alone opens it. */
export function useOutbox(shows: OpenOutbox | undefined, hrefWith: HrefWith) {
  const open = shows !== undefined;
  const text = shows === "list" ? undefined : shows;
  return {
    open,
    text,
    hrefOf: (id: number) => hrefWith(id),
    listHref: hrefWith("list"),
    /** One step out of it: from a text to the list, and from there to the page. */
    upHref: hrefWith(text ? "list" : undefined),
    toggle: () => {
      location.hash = hrefWith(open ? undefined : "list");
    },
    close: () => {
      location.hash = hrefWith();
    },
  };
}
type Out = ReturnType<typeof useOutbox>;

/** It counts the whole of it, whichever worksite the page is about. */
export function OutboxToggle({ out }: { out: Out }) {
  const texts = useQuery(outbox).data?.texts ?? [];
  return (
    <button
      type="button"
      class="button agents-toggle outbox-toggle"
      aria-pressed={out.open}
      onClick={out.toggle}
    >
      <OutboxIcon />
      <span class="agents-word">Outbox</span>
      <Unread count={texts.filter(isWaiting).length} what="waiting for you" />
    </button>
  );
}

export function OutboxPanel({ out }: { out: Out }) {
  const answer = useQuery(outbox);
  const one = answer.data?.texts.find(({ id }) => id === out.text);
  // What waited since the outbox was opened keeps its place in the list, whatever becomes of it: nothing jumps.
  const placed = useRef(new Set<number>());
  for (const text of answer.data?.texts ?? []) if (isWaiting(text)) placed.current.add(text.id);
  const close = (
    <button type="button" class="page-close" aria-label="Close the outbox" onClick={out.close}>
      ×
    </button>
  );
  return (
    <div class="beside agents-panel outbox">
      <PanelEdge />
      {one ? (
        <OneText
          key={one.id}
          one={one}
          back={out.listHref}
          next={nextOf(answer.data?.texts ?? [], one, out.hrefOf)}
          tools={
            <>
              <a
                class="button small out-size"
                href={hrefTo({ view: "outbox", text: one.id })}
                onClick={() => leave(one.id)}
              >
                <BiggerIcon /> Open up
              </a>
              {close}
            </>
          }
        />
      ) : (
        <Page title="Outbox" titled={false} tools={close}>
          <Loaded answer={answer}>
            {({ texts }) => <List texts={texts} out={out} placed={placed.current} />}
          </Loaded>
        </Page>
      )}
    </div>
  );
}

/** What waits after this one, so that they can be gone through without the list. */
function nextOf(texts: OutText[], one: OutText, hrefOf: (id: number) => string) {
  const waiting = texts.filter((other) => isWaiting(other) && other.id !== one.id);
  const next = waiting.find(({ id }) => id > one.id) ?? waiting[0];
  return next && { title: next.title, href: hrefOf(next.id), left: waiting.length };
}

export function OutboxPage({ id }: { id: number }) {
  const answer = useQuery(outbox);
  const one = answer.data?.texts.find((text) => text.id === id);
  // Back beside the page that it was opened from, with the text that is open now.
  const came = cameFrom("#/outbox/");
  const back = came?.includes("outbox=")
    ? came.replace(/outbox=\w+/, `outbox=${id}`)
    : hrefTo({ ...BOARD, outbox: id });
  if (!one) {
    return (
      <Page title="Outbox" back={back}>
        <Loaded answer={answer}>{() => <Empty title="This text is not there any more" />}</Loaded>
      </Page>
    );
  }
  const hrefOf = (text: number) => hrefTo({ view: "outbox", text });
  return (
    <div class="outbox outbox-alone">
      <OneText
        key={id}
        one={one}
        back={back}
        next={nextOf(answer.data?.texts ?? [], one, hrefOf)}
        tools={
          <a
            class="button small out-size"
            href={back}
            onClick={(event) => {
              leave(id);
              event.preventDefault();
              retreat(back);
            }}
          >
            <SmallerIcon /> Back to the side
          </a>
        }
      />
    </div>
  );
}

function List({ texts, out, placed }: { texts: OutText[]; out: Out; placed: ReadonlySet<number> }) {
  const marked = new Set(texts.map(({ worksite }) => worksite)).size > 1;
  const others = texts.filter(({ id }) => !placed.has(id));
  const group = (name: string, some: OutText[], empty?: ComponentChildren) =>
    some.length > 0 ? (
      <section class="out-group" aria-label={name}>
        <h2>{name}</h2>
        <ul>
          {some.map((one) => (
            <Row key={one.id} one={one} marked={marked} href={out.hrefOf(one.id)} />
          ))}
        </ul>
      </section>
    ) : (
      empty
    );
  return (
    <div class="out-list">
      {group(
        "Waiting for your yes",
        texts.filter(({ id }) => placed.has(id)),
        <Empty title="Nothing waits for you">
          <p>Texts that agents want to send in your name come here first.</p>
        </Empty>,
      )}
      {group(
        "On their way",
        others.filter((one) => !isOver(one)),
      )}
      {group("Done", others.filter(isOver))}
    </div>
  );
}

function agoWords(at: number): string {
  const minutes = Math.round((Date.now() - at) / 60_000);
  if (minutes < 1) return "now";
  return minutes < 60 ? `${minutes} min` : `${Math.round(minutes / 60)} h`;
}

function Row({ one, marked, href }: { one: OutText; marked: boolean; href: string }) {
  const { state, author } = one;
  const name = author.kind === "foreman" ? "the Foreman" : personName(author);
  const isAgain = one.comments.some(({ sent_at }) => sent_at !== null);
  const badge = {
    waiting: isAgain && <span class="state state-ready">New version</span>,
    failed: <span class="state agent-blocked">Could not be sent</span>,
    leaving: <span class="state">Goes out</span>,
    sending: <span class="state">Goes out</span>,
    back: <span class="state">Back with {name}</span>,
    sent: <span class="state state-done">Sent</span>,
    dropped: <span class="state">Not sent</span>,
  }[state.is];
  const at = "at" in state && state.is !== "leaving" ? state.at : newest(one).at;
  return (
    <li>
      <a class="out-row" href={href}>
        <span class="out-row-head">
          {marked && <WorksiteMark worksite={one.worksite} />}
          <strong>{one.title}</strong>
          {badge}
          <span class="quiet">
            <Time at={at}>{agoWords(at)}</Time>
          </span>
        </span>
        <span class="quiet">{one.summary}</span>
      </a>
    </li>
  );
}
