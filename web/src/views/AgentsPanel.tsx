import type { VNode } from "preact";
import { useCallback, useEffect, useState } from "preact/hooks";
import { queries, useQuery } from "../data";
import { hrefTo, type OpenAgents, retreat } from "../route";
import { Unread } from "../ui/bits";
import { Toggle } from "../ui/Dialog";
import { AgentsIcon } from "../ui/icons";
import { Loaded } from "../ui/Loaded";
import { PanelEdge } from "../ui/PanelEdge";
import { usePhone } from "../ui/phone";
import { Page } from "../ui/Shell";
import type { AgentId, WorksiteKey } from "../wire";
import { isStuck } from "../words";
import { WorksiteAgents } from "./Agents";
import { SessionPage } from "./Session";

/** Whether this browser keeps the panel of a page open, unless it refuses storage. */
function useKept(page: "channels" | "board"): [boolean, (open: boolean) => void] {
  const key = `hopper:agents-panel:${page}`;
  const [kept, setKept] = useState(() => {
    try {
      return localStorage.getItem(key) !== null;
    } catch {
      return false;
    }
  });
  const keep = useCallback(
    (next: boolean) => {
      setKept(next);
      try {
        if (next) localStorage.setItem(key, "1");
        else localStorage.removeItem(key);
      } catch {
        // It stays as it is on this page.
      }
    },
    [key],
  );
  return [kept, keep];
}

/**
 * The panel of agents on a page. A wide screen keeps it open or closed from one visit to the next. A phone starts
 * without it, since there it covers the page: only the address opens it, so that the browser's back button closes it.
 */
export function useAgentsPanel({
  page,
  shows,
  covered,
  hrefWith,
}: {
  page: "channels" | "board";
  /** What the address says the panel shows. */
  shows: OpenAgents | undefined;
  /** A ticket lies on top of it. */
  covered: boolean;
  /** The address of this page with no ticket, and the panel showing that. */
  hrefWith: (shows?: OpenAgents) => string;
}) {
  const phone = usePhone();
  const [kept, keep] = useKept(page);
  // What the address opened stays open on the way back to the list.
  useEffect(() => {
    if (shows && !phone) keep(true);
  }, [shows, phone, keep]);

  const open = shows !== undefined || (!phone && kept);
  const listHref = hrefWith(phone ? "list" : undefined);

  const close = () => {
    keep(false);
    if (phone) retreat(hrefWith());
    else location.hash = hrefWith();
  };

  return {
    open,
    /** Open and in sight. */
    seen: open && !covered,
    agent: shows === "list" ? undefined : shows,
    listHref,
    agentHref: (id: AgentId) => hrefWith(id),
    toggle: () => {
      if (open && !covered) return close();
      keep(true);
      location.hash = hrefWith(shows ?? (phone ? "list" : undefined));
    },
    close,
    /** For a click inside the panel: on a phone, its way back is the browser's own. */
    backed: (event: MouseEvent) => {
      const link = event.target instanceof Element && event.target.closest("a.page-back");
      if (!phone || !link) return;
      event.preventDefault();
      retreat(listHref);
    },
  };
}

type Panel = ReturnType<typeof useAgentsPanel>;

/** Opens and closes the panel, and says how many of its agents wait for somebody. */
export function AgentsToggle({
  worksite,
  panel,
}: {
  /** Null is every worksite. */
  worksite: WorksiteKey | null;
  panel: Panel;
}) {
  const agents = useQuery(queries.agents({ worksite })).data?.agents ?? [];
  return (
    <button
      type="button"
      class="button agents-toggle"
      aria-pressed={panel.seen}
      onClick={panel.toggle}
    >
      <AgentsIcon />
      <span class="agents-word">Agents</span>
      <Unread count={agents.filter(isStuck).length} what="waiting for you" />
    </button>
  );
}

/** The agents of one worksite or of all, or the session of one of them. */
export function AgentsPanel({ worksite, panel }: { worksite: WorksiteKey | null; panel: Panel }) {
  const close = (
    <button type="button" class="page-close" aria-label="Close the agents" onClick={panel.close}>
      ×
    </button>
  );
  const list = <AgentList key={worksite} worksite={worksite} panel={panel} close={close} />;
  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: it only changes where the way back inside leads
    // biome-ignore lint/a11y/useKeyWithClickEvents: a key on a link is a click
    <div class="beside agents-panel" hidden={!panel.seen} onClick={panel.backed}>
      <PanelEdge />
      {panel.agent ? (
        <OneAgent
          key={panel.agent}
          id={panel.agent}
          worksite={worksite}
          panel={panel}
          close={close}
          list={list}
        />
      ) : (
        list
      )}
    </div>
  );
}

function OneAgent({
  id,
  worksite,
  panel,
  close,
  list,
}: {
  id: AgentId;
  worksite: WorksiteKey | null;
  panel: Panel;
  close: VNode;
  list: VNode;
}) {
  const agent = useQuery(queries.agent(id)).data;
  // An address can name an agent of another worksite. The panel is about the open one.
  if (agent && worksite !== null && agent.worksite !== worksite) return list;
  return (
    <SessionPage
      id={id}
      back={panel.listHref}
      titled={false}
      tools={
        <>
          <a
            class="page-close"
            href={hrefTo({ view: "agents", agent: id })}
            aria-label="Open on a page of its own"
            title="Open on a page of its own"
          >
            ↗
          </a>
          {close}
        </>
      }
    />
  );
}

function AgentList({
  worksite,
  panel,
  close,
}: {
  worksite: WorksiteKey | null;
  panel: Panel;
  close: VNode;
}) {
  const [closed, setClosed] = useState(false);
  const agents = useQuery(queries.agents({ worksite, closed }));
  const worksites = useQuery(queries.worksites()).data?.worksites ?? [];
  return (
    <Page title="Agents" titled={false} tools={close}>
      <div class="sidebar">
        <Loaded answer={agents}>
          {(held) => (
            <>
              {worksites
                .filter(({ key }) => worksite === null || key === worksite)
                .map((one) => (
                  <WorksiteAgents
                    key={one.key}
                    worksite={one}
                    open={null}
                    hrefOf={panel.agentHref}
                    agents={held.agents.filter((agent) => agent.worksite === one.key)}
                  />
                ))}
            </>
          )}
        </Loaded>
        <div class="sidebar-foot">
          <Toggle on={closed} onChange={setClosed}>
            Show closed agents
          </Toggle>
        </div>
      </div>
    </Page>
  );
}
