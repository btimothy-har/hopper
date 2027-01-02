import type { ComponentChildren } from "preact";
import { useEffect, useState } from "preact/hooks";
import { api, cache, queries, signOut, useQuery } from "../data";
import { useFolded } from "../folded";
import {
  go,
  hrefTo,
  type OpenAgents,
  type OpenOutbox,
  type OpenTicket,
  parseRoute,
  swap,
} from "../route";
import { Unread } from "../ui/bits";
import { Failure, Field, FormDialog, Toggle, useSending } from "../ui/Dialog";
import { useEscape } from "../ui/escape";
import { FoldIcon } from "../ui/icons";
import { Loaded } from "../ui/Loaded";
import { usePhone } from "../ui/phone";
import { Page, Split } from "../ui/Shell";
import { useTitle } from "../ui/title";
import type { AgentId, Conversation, Worksite, WorksiteKey } from "../wire";
import { agentId, channelsIn } from "../words";
import { AgentsPanel, AgentsToggle, useAgentsPanel } from "./AgentsPanel";
import { ChannelMore } from "./ChannelMore";
import { FromTheEnd, PostComposer, Posts } from "./Conversation";
import {
  bringOnline,
  isOffline,
  Presence,
  StoppedForeman,
  useForeman,
  WorksitePresence,
} from "./Foreman";
import { OutboxPanel, OutboxToggle, useOutbox } from "./outbox/Outbox";
import { SessionPage } from "./Session";
import { SummaryBanner } from "./SummaryBanner";
import { TicketBeside } from "./Ticket";
import { AddWorksite, ByWorksite, WorksiteMark } from "./worksites";

const LIST = hrefTo({ view: "channels", conversation: null });

export function ChannelsView({
  conversation,
  ticket = null,
  agents,
  outbox,
}: {
  conversation: number | null;
  ticket?: OpenTicket | null;
  /** What the address says the panel of agents shows. */
  agents?: OpenAgents | undefined;
  outbox?: OpenOutbox | undefined;
}) {
  useTitle(conversation ? null : "Channels");
  const all = useQuery(queries.conversations(true)).data?.conversations ?? [];
  const channelOf = (id: number | null) =>
    all.find((one) => one.id === id && one.kind === "channel");
  // The panel is about the worksite of a channel, so there is none without one.
  const worksite = channelOf(conversation)?.worksite;
  const hrefWith = (shows?: OpenAgents, id = conversation) =>
    hrefTo({ view: "channels", conversation: id, ...(shows && { agents: shows }) });
  const out = useOutbox(ticket ? undefined : outbox, (shows) =>
    hrefTo({ view: "channels", conversation, ...(shows && { outbox: shows }) }),
  );
  const panel = useAgentsPanel({
    page: "channels",
    shows: agents,
    covered: ticket !== null || out.open,
    hrefWith,
  });
  const open = worksite !== undefined && panel.open;
  // A phone shows one thing at a time. The address says so before the channel's worksite is known.
  const phone = usePhone();
  const covered = phone && (ticket !== null || out.open || agents !== undefined);
  const back = hrefWith(agents);
  useEscape(ticket ? back : out.open ? out.upHref : open && panel.agent ? panel.listHref : null);

  /** A link to a ticket or a text opens it beside the conversation, which stays as it is. A new tab has its page. */
  const beside = (event: MouseEvent) => {
    if (!conversation || event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey) {
      return;
    }
    const link = event.target instanceof Element && event.target.closest("a");
    if (!link) return;
    const route = parseRoute(link.hash);
    if (link.origin !== location.origin) return;
    if (route.view === "outbox" && !link.closest(".outbox .page-head")) {
      event.preventDefault();
      location.hash = out.hrefOf(route);
      return;
    }
    // The way to a ticket's page of its own leads where it says.
    if (route.view !== "ticket" || route.alone) return;
    event.preventDefault();
    const { worksite, number } = route;
    go({
      view: "channels",
      conversation,
      ticket: { worksite, number },
      ...(agents && { agents }),
    });
  };

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: it only changes where the links inside lead
    // biome-ignore lint/a11y/useKeyWithClickEvents: a key on a link is a click
    <div
      class={[
        "channels-split",
        (ticket || out.open || open) && "open",
        (out.open || open) && "with-agents",
      ]
        .filter(Boolean)
        .join(" ")}
      onClick={beside}
    >
      <Split
        name="Conversations"
        list={
          <Sidebar
            open={conversation}
            // The panel stays on what it shows for as long as the worksite stays.
            hrefOf={(one) =>
              hrefWith(channelOf(one.id)?.worksite === worksite ? agents : undefined, one.id)
            }
            agentHref={worksite === undefined ? undefined : panel.agentHref}
          />
        }
      >
        {conversation && (
          <OpenConversation
            key={conversation}
            id={conversation}
            agentHref={panel.agentHref}
            covered={covered}
            tools={
              worksite !== undefined && (
                <>
                  <OutboxToggle out={out} />
                  <AgentsToggle worksite={worksite} panel={panel} />
                </>
              )
            }
          />
        )}
      </Split>
      {ticket && <TicketBeside ticket={ticket} back={back} />}
      {out.open && <OutboxPanel out={out} />}
      {open && <AgentsPanel worksite={worksite} panel={panel} />}
    </div>
  );
}

function Sidebar({
  open,
  hrefOf,
  agentHref,
}: {
  open: number | null;
  /** Where the row of a channel leads. */
  hrefOf: (channel: Conversation) => string;
  /** Where the Foreman of the open worksite leads. */
  agentHref: ((agent: AgentId) => string) | undefined;
}) {
  const [archived, setArchived] = useState(false);
  const conversations = useQuery(queries.conversations(archived));
  const leaving = useSending(signOut);

  return (
    <div class="sidebar">
      <div class="sidebar-head">
        <h1 class="sidebar-title">Channels</h1>
        <AddWorksite look="button small" />
      </div>
      <ByWorksite answer={conversations}>
        {(worksite, all) => (
          <WorksiteGroup
            key={worksite.key}
            worksite={worksite}
            open={open}
            hrefOf={hrefOf}
            agentHref={agentHref}
            conversations={all.conversations.filter((one) => one.worksite === worksite.key)}
          />
        )}
      </ByWorksite>
      <div class="sidebar-foot">
        <Toggle on={archived} onChange={setArchived}>
          Show archived channels
        </Toggle>
        <button type="button" class="link" onClick={() => void leaving.send()}>
          Sign out
        </button>
        <Failure message={leaving.failure} />
      </div>
    </div>
  );
}

function WorksiteGroup({
  worksite,
  conversations,
  open,
  hrefOf,
  agentHref,
}: {
  worksite: Worksite;
  conversations: Conversation[];
  open: number | null;
  hrefOf: (channel: Conversation) => string;
  agentHref: ((agent: AgentId) => string) | undefined;
}) {
  const [opening, setOpening] = useState(false);
  const [folded, setFolded] = useFolded(worksite.key);
  const agents = useQuery(queries.agents({ worksite: worksite.key })).data?.agents;
  // What is new or open stays in sight, also in a folded category.
  const shown = channelsIn(conversations).filter(
    (one) => !folded || one.unread > 0 || one.id === open,
  );

  return (
    <section class="worksite-group" aria-label={worksite.label}>
      <header>
        <h2 title={worksite.key}>
          <button
            type="button"
            class="category"
            aria-expanded={!folded}
            onClick={() => setFolded(!folded)}
          >
            <FoldIcon />
            <WorksiteMark worksite={worksite.key} size="large" />
          </button>
        </h2>
        {agents !== undefined && (
          <WorksitePresence
            agents={agents}
            hrefOf={conversations.some((one) => one.id === open) ? agentHref : undefined}
          />
        )}
        <button
          type="button"
          class="icon-button"
          aria-label={`Open a channel in ${worksite.label}`}
          onClick={() => setOpening(true)}
        >
          +
        </button>
      </header>
      <ul aria-label="Channels">
        {shown.map((one) => (
          <li key={one.id}>
            <a
              href={hrefOf(one)}
              class={one.unread > 0 ? "row has-unread" : "row"}
              aria-current={one.id === open ? "page" : undefined}
            >
              <span class="row-mark">#</span>
              <span class="row-name">{one.name}</span>
              {one.archived_at !== null && <span class="quiet">archived</span>}
              <Unread count={one.unread} />
            </a>
            {one.kind === "channel" && <ChannelMore channel={one} />}
          </li>
        ))}
      </ul>
      {opening && <OpenChannelDialog worksite={worksite} onClose={() => setOpening(false)} />}
    </section>
  );
}

function OpenChannelDialog({ worksite, onClose }: { worksite: Worksite; onClose: () => void }) {
  const [name, setName] = useState("");
  const [description, setDescription] = useState("");
  return (
    <FormDialog
      title={`Open a channel in ${worksite.label}`}
      submit="Open"
      onClose={onClose}
      onSubmit={async () => {
        const channel = await api.openChannel({
          worksite: worksite.key,
          name,
          description,
        });
        go({ view: "channels", conversation: channel.id });
      }}
    >
      <Field label="Name">
        <input
          required
          value={name}
          autocomplete="off"
          onInput={(event) => setName(event.currentTarget.value)}
        />
      </Field>
      <Field label="Description">
        <input
          value={description}
          autocomplete="off"
          onInput={(event) => setDescription(event.currentTarget.value)}
        />
      </Field>
    </FormDialog>
  );
}

function OpenConversation({
  id,
  agentHref,
  tools,
  covered,
}: {
  id: number;
  agentHref: (agent: AgentId) => string;
  tools: ComponentChildren;
  /** Something lies on top of all of it, so nobody sees its posts. */
  covered: boolean;
}) {
  const answer = useQuery(queries.posts(id));
  const conversation = answer.data?.conversation;
  if (conversation?.kind === "ticket") {
    return <ToTicket worksite={conversation.worksite} number={conversation.number} />;
  }
  if (conversation?.kind === "channel") {
    return (
      <Channel conversation={conversation} agentHref={agentHref} tools={tools} covered={covered} />
    );
  }
  if (conversation?.kind === "direct") return <AgentOf conversation={conversation} />;
  return (
    <Page title="Conversation" back={LIST}>
      <Loaded answer={answer}>{() => null}</Loaded>
    </Page>
  );
}

/** A ticket is talked about on its own page, whatever address led here. */
function ToTicket({ worksite, number }: { worksite: WorksiteKey; number: number }) {
  useEffect(() => {
    swap(hrefTo({ view: "ticket", worksite, number }));
  }, [worksite, number]);
  return null;
}

/** The app has no page for what Hopper and an agent tell each other. Its session shows all of it. */
function AgentOf({ conversation }: { conversation: Extract<Conversation, { kind: "direct" }> }) {
  const id = agentId(conversation.agent);
  return id && <SessionPage id={id} />;
}

function Channel({
  conversation,
  agentHref,
  tools,
  covered,
}: {
  conversation: Extract<Conversation, { kind: "channel" }>;
  covered: boolean;
  agentHref: (agent: AgentId) => string;
  /** Stands at the right end of the bar. */
  tools: ComponentChildren;
}) {
  const { id, name, description } = conversation;
  const archived = conversation.archived_at !== null;
  const opening = useSending(async () => {
    await api.editChannel(id, { archived: false });
    cache.again(queries.posts(id).path);
  });

  const summary = useQuery(queries.summary(id));

  const foreman = useForeman(conversation.worksite);
  const starting = useSending(async () => {
    if (foreman !== undefined && isOffline(foreman))
      await bringOnline(conversation.worksite, foreman);
  });

  const reopen = (
    <button
      type="button"
      class="button"
      disabled={opening.sending}
      onClick={() => void opening.send()}
    >
      Open it again
    </button>
  );

  return (
    <Page
      title={`#${name}`}
      lead={<WorksiteMark worksite={conversation.worksite} />}
      back={LIST}
      tools={
        <div class="channel-tools">
          {foreman !== undefined && <Presence foreman={foreman} hrefOf={agentHref} />}
          {tools}
        </div>
      }
      scrolls={false}
      foot={
        <>
          <Failure message={opening.failure} />
          {archived ? (
            <p class="archived">This channel is archived and takes no posts. {reopen}</p>
          ) : (
            <>
              {foreman?.state === "stopped" && <StoppedForeman foreman={foreman} />}
              <PostComposer
                id={id}
                label={`Write in #${name}`}
                onPosted={() => void starting.send()}
              />
              <Failure
                message={
                  starting.failure &&
                  `Your message is kept, but the Foreman did not start: ${starting.failure}`
                }
              />
            </>
          )}
        </>
      }
    >
      <div class="channel-body">
        {description && <p class="channel-about">{description}</p>}
        <SummaryBanner id={id} answer={summary} />
        <FromTheEnd>
          <Posts
            id={id}
            covered={covered}
            // Its banner takes room from the posts, which would move them after they were opened.
            ready={summary.data !== undefined || summary.error !== null}
          />
        </FromTheEnd>
      </div>
    </Page>
  );
}
