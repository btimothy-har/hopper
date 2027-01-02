import type { ComponentChildren } from "preact";
import { useQuery } from "../../data";
import { isOver, isWaiting, newest, type OutText, outbox } from "../../outbox";
import { BOARD, hrefTo, type OpenOutbox } from "../../route";
import { Time, Unread } from "../../ui/bits";
import { OutboxIcon } from "../../ui/icons";
import { Loaded } from "../../ui/Loaded";
import { PanelEdge } from "../../ui/PanelEdge";
import { Empty, Page } from "../../ui/Shell";
import { personName } from "../../words";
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
                class="page-close"
                href={hrefTo({ view: "outbox", text: one.id })}
                aria-label="Open on a page of its own"
                title="Open on a page of its own"
              >
                ↗
              </a>
              {close}
            </>
          }
        />
      ) : (
        <Page title="Outbox" titled={false} tools={close}>
          <Loaded answer={answer}>{({ texts }) => <List texts={texts} out={out} />}</Loaded>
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
  const back = hrefTo({ ...BOARD, outbox: id });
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
          <a class="page-close" href={back} aria-label="Back beside the board">
            ×
          </a>
        }
      />
    </div>
  );
}

function List({ texts, out }: { texts: OutText[]; out: Out }) {
  const group = (name: string, some: OutText[], empty?: ComponentChildren) =>
    some.length > 0 ? (
      <section class="out-group" aria-label={name}>
        <h2>{name}</h2>
        <ul>
          {some.map((one) => (
            <Row key={one.id} one={one} href={out.hrefOf(one.id)} />
          ))}
        </ul>
      </section>
    ) : (
      empty
    );
  const over = texts.filter(isOver);
  return (
    <div class="out-list">
      {group(
        "Waiting for your yes",
        texts.filter(isWaiting),
        <Empty title="Nothing waits for you">
          <p>Texts that agents want to send in your name come here first.</p>
        </Empty>,
      )}
      {group(
        "On their way",
        texts.filter((one) => !isWaiting(one) && !isOver(one)),
      )}
      {group("Done", over)}
    </div>
  );
}

function agoWords(at: number): string {
  const minutes = Math.round((Date.now() - at) / 60_000);
  if (minutes < 1) return "now";
  return minutes < 60 ? `${minutes} min` : `${Math.round(minutes / 60)} h`;
}

function Row({ one, href }: { one: OutText; href: string }) {
  const { state, author } = one;
  const name = personName(author);
  const isAgain = one.comments.some(({ sent_at }) => sent_at !== null);
  const line = {
    waiting: `${name} asks, because ${one.why}`,
    failed: "It could not be sent",
    leaving: "Goes out in a moment",
    sending: "Is being sent",
    back: `${name} is changing it`,
    sent: "Sent",
    dropped: "Not sent: you said no",
  }[state.is];
  const at = "at" in state && state.is !== "leaving" ? state.at : newest(one).at;
  return (
    <li>
      <a class="out-row" href={href}>
        <span class="out-row-head">
          <strong>{one.title}</strong>
          {state.is === "waiting" && isAgain && <span class="state state-ready">New version</span>}
          {state.is === "failed" && <span class="state agent-blocked">Not sent</span>}
          <span class="quiet">
            <Time at={at}>{agoWords(at)}</Time>
          </span>
        </span>
        <span class={state.is === "failed" ? "failure" : "quiet"}>{line}</span>
      </a>
    </li>
  );
}
