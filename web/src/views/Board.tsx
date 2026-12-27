import { queries, useQuery } from "../data";
import { BOARD, type BoardRoute, go, hrefTo, type OpenAgents, type OpenTicket } from "../route";
import { Progress } from "../ui/bits";
import { Toggle } from "../ui/Dialog";
import { useEscape } from "../ui/escape";
import { Loaded } from "../ui/Loaded";
import { Empty, Page } from "../ui/Shell";
import type { Ticket, TicketLabel, TicketNumber, Worksite, WorksiteKey } from "../wire";
import { STATES } from "../words";
import { AgentsPanel, AgentsToggle, useAgentsPanel } from "./AgentsPanel";
import { Columns } from "./Columns";
import { TicketBeside } from "./Ticket";
import { AddWorksite } from "./worksites";

const ticketKey = (worksite: WorksiteKey, number: TicketNumber) => `${number} ${worksite}`;

/** The board, with the open ticket beside it. A phone shows one of the two. */
export function BoardView({ board, open }: { board: BoardRoute; open: OpenTicket | null }) {
  const worksites = useQuery(queries.worksites());
  const none = worksites.data?.worksites.length === 0;
  const back = hrefTo(board);

  const { agents, ...bare } = board;
  const panel = useAgentsPanel({
    page: "board",
    shows: agents,
    covered: open !== null,
    hrefWith: (shows?: OpenAgents) => hrefTo({ ...bare, ...(shows && { agents: shows }) }),
  });
  useEscape(open ? back : panel.open && panel.agent ? panel.listHref : null);

  return (
    <div class={open || panel.open ? "board-split open" : "board-split"}>
      <div class="board-main">
        <Page
          title="Board"
          tools={
            !none && (
              <div class="board-tools">
                <a class="button strong" href={hrefTo({ view: "file", worksite: board.worksite })}>
                  File a ticket
                </a>
                <AgentsToggle worksite={board.worksite} panel={panel} />
              </div>
            )
          }
        >
          <Loaded answer={worksites}>
            {(held) =>
              none ? (
                <Empty title="No worksites yet">
                  <p>A worksite is a repository, or a folder in one. Tickets belong to it.</p>
                  <AddWorksite look="button strong" />
                </Empty>
              ) : (
                <Tickets board={board} worksites={held.worksites} open={open} />
              )
            }
          </Loaded>
        </Page>
      </div>
      {open && <TicketBeside ticket={open} back={back} />}
      {panel.open && <AgentsPanel worksite={board.worksite} panel={panel} />}
    </div>
  );
}

function Tickets({
  board,
  worksites,
  open,
}: {
  board: BoardRoute;
  worksites: Worksite[];
  open: OpenTicket | null;
}) {
  const { worksite, labels, under, closed } = board;
  // Named in full only when closed ones are wanted: the server leaves them out by itself.
  const answer = useQuery(queries.tickets({ worksite, ...(closed && { states: STATES }) }));
  const talk = useQuery(queries.conversations()).data?.conversations ?? [];

  const held = answer.data?.tickets ?? [];
  const byKey = new Map(held.map((one) => [ticketKey(one.worksite, one.number), one]));
  const parentOf = ({ worksite, parent }: Ticket) =>
    parent === null ? undefined : byKey.get(ticketKey(worksite, parent));
  // A dot, with no number, for a ticket that has something unread from agents, and for the parent of one that has. The
  // dots look at every ticket, closed ones too: a closed child with unread talk still lights its parent.
  const every = useQuery(queries.tickets({ worksite, states: STATES })).data?.tickets ?? [];
  const everyByKey = new Map(every.map((one) => [ticketKey(one.worksite, one.number), one]));
  const unread = new Set(
    talk.filter((one) => one.kind === "ticket" && one.unread > 0).map((one) => one.id),
  );
  const dots = new Set<number>();
  for (const one of every.filter((ticket) => unread.has(ticket.conversation_id))) {
    dots.add(one.conversation_id);
    const up =
      one.parent === null ? undefined : everyByKey.get(ticketKey(one.worksite, one.parent));
    if (up) dots.add(up.conversation_id);
  }
  // A ticket under another is on that one's own board. A filter looks for it wherever it is, and one whose parent is
  // not here has no other place to be.
  const searches = labels.length > 0;
  const fits = (ticket: Ticket) =>
    (under === null ? searches || !parentOf(ticket) : ticket.parent === under) &&
    labels.every((name) => ticket.labels.some((label) => label.name === name));

  return (
    <>
      {worksite && under && <Trail board={board} worksite={worksite} number={under} />}
      <Filters board={board} worksites={worksites} tickets={held} />
      <Loaded answer={answer}>
        {({ tickets, more }) => (
          <>
            {more && (
              <p class="quiet board-more">
                There are more tickets than fit here. Choose a worksite.
              </p>
            )}
            <Columns
              states={STATES.filter((state) => closed || state !== "closed")}
              tickets={tickets.filter(fits)}
              facts={{
                board,
                open,
                inEvery: worksite === null && worksites.length > 1,
                dots,
              }}
            />
          </>
        )}
      </Loaded>
    </>
  );
}

/** Which ticket the board is under, and the way back up. */
function Trail({
  board,
  worksite,
  number,
}: {
  board: BoardRoute;
  worksite: WorksiteKey;
  number: TicketNumber;
}) {
  const ticket = useQuery(queries.ticket(worksite, number)).data;
  const parent = ticket?.parent_ticket;
  return (
    <nav class="trail" aria-label="Where this board is">
      <a
        href={hrefTo({
          ...BOARD,
          worksite: board.worksite,
          ...(board.agents && { agents: board.agents }),
        })}
      >
        All tickets
      </a>
      {parent && (
        <>
          <span aria-hidden="true">›</span>
          <a href={hrefTo({ ...board, under: parent.number })}>
            #{parent.number} {parent.title}
          </a>
        </>
      )}
      <span aria-hidden="true">›</span>
      <a href={hrefTo({ view: "ticket", worksite, number })} aria-current="location">
        #{number} {ticket?.title}
      </a>
      {ticket && <Progress {...ticket.children} />}
    </nav>
  );
}

function Filters({
  board,
  worksites,
  tickets,
}: {
  board: BoardRoute;
  worksites: Worksite[];
  tickets: Ticket[];
}) {
  const show = (changed: Partial<BoardRoute>) => go({ ...board, ...changed });
  const labels = new Map<string, TicketLabel>();
  // One from the address stays choosable even when no ticket has it any more.
  for (const name of board.labels) labels.set(name, { name, colour: "cyan" });
  for (const label of tickets.flatMap((one) => one.labels)) labels.set(label.name, label);
  const sorted = [...labels.values()].sort((a, b) => a.name.localeCompare(b.name));
  const toggled = (name: string) =>
    board.labels.includes(name)
      ? board.labels.filter((one) => one !== name)
      : [...board.labels, name];

  return (
    <div class="filters">
      {worksites.length > 1 && (
        <select
          aria-label="Worksite"
          value={board.worksite ?? ""}
          onChange={(event) => {
            // The open agent is one of the worksite that is left.
            const { agents, ...bare } = board;
            go({
              ...bare,
              worksite: event.currentTarget.value || null,
              labels: [],
              under: null,
              ...(agents && { agents: "list" }),
            });
          }}
        >
          <option value="">Every worksite</option>
          {worksites.map((worksite) => (
            <option key={worksite.key} value={worksite.key}>
              {worksite.label}
            </option>
          ))}
        </select>
      )}
      {sorted.length > 0 && (
        <fieldset class="chips">
          <legend class="hidden">Labels</legend>
          {sorted.map(({ name, colour }) => (
            <button
              key={name}
              type="button"
              class={`chip label label-${colour}`}
              aria-pressed={board.labels.includes(name)}
              onClick={() => show({ labels: toggled(name) })}
            >
              {name}
            </button>
          ))}
        </fieldset>
      )}
      <Toggle on={board.closed} onChange={(closed) => show({ closed })}>
        Closed
      </Toggle>
    </div>
  );
}
