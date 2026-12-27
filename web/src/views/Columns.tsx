import { useRef, useState } from "preact/hooks";
import { api, ticketsMoved } from "../data";
import { type Drop, dropOn, rankAt } from "../moves";
import { type BoardRoute, hrefTo, type OpenTicket } from "../route";
import { Labels, Progress } from "../ui/bits";
import { ActionButton, Failure } from "../ui/Dialog";
import type { ActOnTicket, Ticket, TicketNumber, TicketState, WorksiteKey } from "../wire";
import { personName, reasonNames, stateNames, type TicketOffer, whyOf } from "../words";
import { ActionDialog } from "./ticket-dialogs";
import { WorksiteMark } from "./worksites";

/** What a card shows besides its ticket. */
/** A ticket among the tickets of every worksite, by its worksite and number. */
export const ticketKey = (worksite: WorksiteKey, number: TicketNumber) => `${number} ${worksite}`;

interface Facts {
  board: BoardRoute;
  open: OpenTicket | null;
  /** Whether tickets of every worksite are shown, so that each has to say which one it is in. */
  inEvery: boolean;
  /** The tickets that show a dot, by `ticketKey`: something agents said that the person has not read. */
  dots: ReadonlySet<string>;
}

/** Where a dragged card would land: before the card at `index` of a column. */
interface Gap {
  state: TicketState;
  index: number;
}

/** The tickets of a board, a column for each state. A card is dragged from one to another, or moved by its buttons. */
export function Columns({
  states,
  tickets,
  facts,
}: {
  states: readonly TicketState[];
  tickets: Ticket[];
  facts: Facts;
}) {
  const [dragged, setDragged] = useState<Ticket | null>(null);
  const [gap, setGap] = useState<Gap | null>(null);
  const [asking, setAsking] = useState<{ ticket: Ticket; offer: TicketOffer } | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  const inState = (state: TicketState) => tickets.filter((ticket) => ticket.state === state);

  const land = (ticket: Ticket, { state, index }: Gap): Drop | null =>
    dropOn(ticket, state, rankAt(ticket, inState(state), index));

  const drop = async () => {
    const ticket = dragged;
    const found = ticket && gap && land(ticket, gap);
    setDragged(null);
    setGap(null);
    if (!ticket || !found) return;
    setFailure(null);
    if ("ask" in found) {
      setAsking({ ticket, offer: found.ask });
      return;
    }
    // It was put back where it came from.
    if (found.act.action === "rerank" && found.act.rank === ticket.rank) return;
    try {
      await api.act(ticket.worksite, ticket.number, found.act);
    } catch (error) {
      setFailure(whyOf(error));
    } finally {
      ticketsMoved(ticket.worksite);
    }
  };

  return (
    <>
      <div class="board-more">
        <Failure message={failure} />
      </div>
      <div class={dragged ? "board dragging" : "board"}>
        {states.map((state) => (
          <Column
            key={state}
            state={state}
            tickets={inState(state)}
            facts={facts}
            dragged={dragged}
            takes={dragged !== null && land(dragged, { state, index: 0 }) !== null}
            gap={gap?.state === state ? gap.index : null}
            onDrag={setDragged}
            onOver={(index) => setGap(index === null ? null : { state, index })}
            onDrop={() => void drop()}
          />
        ))}
      </div>
      {asking && (
        <ActionDialog ticket={asking.ticket} offer={asking.offer} onClose={() => setAsking(null)} />
      )}
    </>
  );
}

function Column({
  state,
  tickets,
  facts,
  dragged,
  takes,
  gap,
  onDrag,
  onOver,
  onDrop,
}: {
  state: TicketState;
  tickets: Ticket[];
  facts: Facts;
  dragged: Ticket | null;
  /** Whether the dragged card can be dropped here. */
  takes: boolean;
  gap: number | null;
  onDrag: (ticket: Ticket | null) => void;
  onOver: (index: number | null) => void;
  onDrop: () => void;
}) {
  const list = useRef<HTMLUListElement>(null);
  // Only the queue has an order that somebody chose.
  const ordered = state === "ready";
  const indexAt = (y: number) => {
    const cards = [...(list.current?.children ?? [])].map((one) => one.getBoundingClientRect());
    const index = cards.findIndex((card) => y < card.top + card.height / 2);
    return index < 0 ? tickets.length : index;
  };
  const look = dragged && (takes ? "takes" : dragged.state === state ? "" : "refuses");

  return (
    <section
      class={["column", look, gap !== null && !ordered && "over"].filter(Boolean).join(" ")}
      aria-label={stateNames[state]}
      onDragOver={(event) => {
        if (!takes) return;
        event.preventDefault();
        onOver(ordered ? indexAt(event.clientY) : 0);
      }}
      onDragLeave={(event) => {
        if (!event.currentTarget.contains(event.relatedTarget as Node | null)) onOver(null);
      }}
      onDrop={(event) => {
        event.preventDefault();
        onDrop();
      }}
    >
      <h2>
        {stateNames[state]} <span class="quiet">{tickets.length}</span>
      </h2>
      <ul ref={list} class={ordered && gap === tickets.length ? "gap-last" : undefined}>
        {tickets.map((ticket, index) => (
          <Card
            key={`${ticket.number} ${ticket.worksite}`}
            ticket={ticket}
            facts={facts}
            above={
              tickets.slice(0, index).findLast((one) => one.worksite === ticket.worksite)?.rank
            }
            below={tickets.slice(index + 1).find((one) => one.worksite === ticket.worksite)?.rank}
            isDragged={ticket === dragged}
            hasGap={ordered && gap === index}
            onDrag={onDrag}
          />
        ))}
      </ul>
    </section>
  );
}

function Card({
  ticket,
  facts: { board, open, inEvery, dots },
  above,
  below,
  isDragged,
  hasGap,
  onDrag,
}: {
  ticket: Ticket;
  facts: Facts;
  /** The ranks of its neighbours on this board, which may hide some in between. */
  above: number | null | undefined;
  below: number | null | undefined;
  isDragged: boolean;
  /** The dragged card would land before it. */
  hasGap: boolean;
  onDrag: (ticket: Ticket | null) => void;
}) {
  const { worksite, number, rank, open_waits: waits, children } = ticket;
  const isOpen = open?.worksite === worksite && open.number === number;
  const looks = ["card", isOpen && "open", isDragged && "dragged", hasGap && "gap"];

  return (
    <li
      class={looks.filter(Boolean).join(" ")}
      draggable={ticket.state !== "closed"}
      onDragStart={(event) => {
        event.dataTransfer?.setData("text/plain", `#${number} ${ticket.title}`);
        if (event.dataTransfer) event.dataTransfer.effectAllowed = "move";
        // A change to the page while the drag begins would end it.
        setTimeout(() => onDrag(ticket));
      }}
      onDragEnd={() => onDrag(null)}
    >
      <p class="card-head">
        {inEvery && <WorksiteMark worksite={worksite} size="small" />}
        <span>#{number}</span>
        {dots.has(ticketKey(worksite, number)) && (
          <>
            <span class="card-dot" aria-hidden="true" />
            <span class="hidden">Something unread</span>
          </>
        )}
      </p>
      <a
        class="card-open"
        href={hrefTo({ view: "ticket", worksite, number })}
        aria-current={isOpen ? "true" : undefined}
        draggable={false}
      >
        <span class="hidden">#{number}</span> {ticket.title}
      </a>
      <p class="card-facts">
        <Labels labels={ticket.labels} />
        {ticket.parent !== null && board.under === null && <span>under #{ticket.parent}</span>}
        {ticket.holder && <span>{personName(ticket.holder)}</span>}
        {ticket.closed_as && <span>{reasonNames[ticket.closed_as]}</span>}
        {waits.length > 0 && (
          <span>waits for {waits.map((waited) => `#${waited}`).join(", ")}</span>
        )}
      </p>
      {children.all > 0 && (
        <a
          class="card-under"
          href={hrefTo({ ...board, worksite, under: number, closed: true })}
          aria-label={`Open the tickets under #${number}`}
          draggable={false}
        >
          <Progress {...children} /> <span aria-hidden="true">›</span>
        </a>
      )}
      {ticket.state === "new" && (
        <QuickMoves ticket={ticket} moves={[["Make ready", { action: "promote" }]]} />
      )}
      {rank !== null && (
        <QuickMoves
          ticket={ticket}
          moves={[
            ...(above ? [["Up", { action: "rerank", rank: above }] as Move] : []),
            ...(below ? [["Down", { action: "rerank", rank: below }] as Move] : []),
          ]}
        />
      )}
    </li>
  );
}

type Move = [name: string, action: ActOnTicket];

/** The same moves as buttons, for a phone and for the keyboard, which cannot drag. */
function QuickMoves({ ticket, moves }: { ticket: Ticket; moves: Move[] }) {
  const { worksite, number } = ticket;
  return (
    <div class="card-moves">
      {moves.map(([name, action]) => (
        <ActionButton
          key={name}
          name={name}
          label={`${name}: #${number}`}
          look="button small"
          action={async () => {
            await api.act(worksite, number, action);
            ticketsMoved(worksite);
          }}
        />
      ))}
    </div>
  );
}
