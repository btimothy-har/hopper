import { useLayoutEffect, useMemo, useState } from "preact/hooks";
import type { AgentId, OutboxNumber, TicketNumber, WalkthroughNumber, WorksiteKey } from "./wire";

// Addresses live after the `#`, so the server only ever has to answer `/`, and a sign-in that ends there works too.

export type Section = "channels" | "board" | "walkthroughs" | "agents" | "settings";

export const SETTINGS_TABS = ["agents", "worksites", "look", "upkeep"] as const;
export type SettingsTab = (typeof SETTINGS_TABS)[number];

/** Which ticket is open beside something else. */
export interface OpenTicket {
  worksite: WorksiteKey;
  number: TicketNumber;
}

/** What the panel of agents shows: their list, or the session of one. */
export type OpenAgents = AgentId | "list";

/** A text of the outbox. */
export interface OpenText {
  worksite: WorksiteKey;
  number: OutboxNumber;
}

/** What the outbox beside a page shows: its list, or one text. */
export type OpenOutbox = OpenText | "list";

/** What is open of a walkthrough: a stop, counted from 1, all that changed, or all comments on it. */
export type WalkthroughAt = number | "diff" | "comments";

export type Route =
  | {
      view: "channels";
      conversation: number | null;
      /** A ticket that is open beside the conversation. */
      ticket?: OpenTicket;
      /** The panel of agents beside the conversation. A wide screen also remembers it, and leaves the list out. */
      agents?: OpenAgents;
      /** The outbox, which lies on top of that panel. */
      outbox?: OpenOutbox;
    }
  | {
      view: "board";
      worksite: WorksiteKey | null;
      /** Only tickets that have all of them. */
      labels: string[];
      /** Only the tickets under this one. */
      under: TicketNumber | null;
      closed: boolean;
      agents?: OpenAgents;
      outbox?: OpenOutbox;
    }
  /** Beside the board, or on a page of its own with `alone`. */
  | { view: "ticket"; worksite: WorksiteKey; number: TicketNumber; alone?: true }
  /** One text of the outbox on a page of its own. */
  | { view: "outbox"; worksite: WorksiteKey; number: OutboxNumber }
  | { view: "walkthroughs" }
  /** Without a `stop` it is the first one. */
  | { view: "walkthrough"; worksite: WorksiteKey; number: WalkthroughNumber; stop?: WalkthroughAt }
  | { view: "file"; worksite: WorksiteKey | null }
  | { view: "agents"; agent: AgentId | null }
  /** Without a tab it is the first one. */
  | { view: "settings"; tab?: SettingsTab }
  | { view: "unknown" };

export type KnownRoute = Exclude<Route, { view: "unknown" }>;

export type BoardRoute = Extract<Route, { view: "board" }>;

export const BOARD: BoardRoute = {
  view: "board",
  worksite: null,
  labels: [],
  under: null,
  closed: false,
};

const UNKNOWN: Route = { view: "unknown" };

const agentIn = (text: string | null | undefined) =>
  text && /^ag_\w+$/.test(text) ? (text as AgentId) : null;

const count = (text: string | undefined) =>
  text && /^[1-9]\d{0,14}$/.test(text) ? Number(text) : null;

/** In one value, such as `12:/work/repo`: the page beside it has a worksite of its own. */
function outboxIn(text: string | null): OpenOutbox | null {
  if (text === "list") return text;
  const [number, worksite] = text?.split(/:(.*)/s) ?? [];
  const found = count(number);
  return found && worksite ? { worksite, number: found } : null;
}

export function parseRoute(hash: string): Route {
  const [path = "", search = ""] = hash.replace(/^#?\/?/, "").split(/\?(.*)/s);
  const [first = "", second, ...rest] = path.split("/");
  const query = new URLSearchParams(search);
  const worksite = query.get("worksite") || null;
  if (first === "walkthroughs" && second) {
    const number = count(second);
    const [at, ...more] = rest;
    const stop = at === "diff" || at === "comments" ? at : count(at);
    if (!number || !worksite || more.length > 0 || (at !== undefined && !stop)) return UNKNOWN;
    return { view: "walkthrough", worksite, number, ...(stop && { stop }) };
  }
  if (rest.length > 0) return UNKNOWN;
  const panel = query.get("agents");
  const shown = panel === "list" ? panel : agentIn(panel);
  const outbox = outboxIn(query.get("outbox"));
  const panels = { ...(shown && { agents: shown }), ...(outbox && { outbox }) };

  if (first === "channels") {
    if (!second) return { view: "channels", conversation: null };
    const conversation = count(second);
    if (!conversation) return UNKNOWN;
    const number = count(query.get("ticket") ?? "");
    const ticket = worksite && number ? { ticket: { worksite, number } } : {};
    return { view: "channels", conversation, ...ticket, ...panels };
  }
  if (first === "agents") {
    if (!second) return { view: "agents", agent: null };
    const agent = agentIn(second);
    return agent ? { view: "agents", agent } : UNKNOWN;
  }
  if (first === "tickets") {
    const number = count(second);
    const alone = query.get("alone") === "1" ? { alone: true as const } : {};
    return number && worksite ? { view: "ticket", worksite, number, ...alone } : UNKNOWN;
  }
  if (first === "outbox") {
    const number = count(second);
    return number && worksite ? { view: "outbox", worksite, number } : UNKNOWN;
  }
  if (first === "settings" && second) {
    const tab = SETTINGS_TABS.find((one) => one === second);
    return tab ? { view: "settings", tab } : UNKNOWN;
  }
  if (second) return UNKNOWN;
  switch (first) {
    case "":
    case "board":
      return {
        view: "board",
        worksite,
        labels: query.getAll("label").filter(Boolean),
        // A number means nothing without its worksite.
        under: worksite ? count(query.get("under") ?? "") : null,
        closed: query.get("closed") === "1",
        ...panels,
      };
    case "file":
      return { view: "file", worksite };
    case "walkthroughs":
      return { view: "walkthroughs" };
    case "settings":
      return { view: "settings" };
    default:
      return UNKNOWN;
  }
}

export function hrefTo(route: KnownRoute): string {
  const query = new URLSearchParams();
  if ("worksite" in route && route.worksite) query.set("worksite", route.worksite);
  let path: string = route.view;
  if (route.view === "channels" && route.conversation) path = `channels/${route.conversation}`;
  if (route.view === "channels" && route.ticket) {
    query.set("ticket", `${route.ticket.number}`);
    query.set("worksite", route.ticket.worksite);
  }
  if (route.view === "channels" || route.view === "board") {
    const { agents, outbox } = route;
    if (agents) query.set("agents", agents);
    if (outbox) {
      query.set("outbox", outbox === "list" ? outbox : `${outbox.number}:${outbox.worksite}`);
    }
  }
  if (route.view === "outbox") path = `outbox/${route.number}`;
  if (route.view === "agents" && route.agent) path = `agents/${route.agent}`;
  if (route.view === "settings" && route.tab) path = `settings/${route.tab}`;
  if (route.view === "walkthrough") {
    path = `walkthroughs/${route.number}${route.stop ? `/${route.stop}` : ""}`;
  }
  if (route.view === "ticket") {
    path = `tickets/${route.number}`;
    if (route.alone) query.set("alone", "1");
  }
  if (route.view === "board") {
    for (const label of route.labels) query.append("label", label);
    if (route.under) query.set("under", `${route.under}`);
    if (route.closed) query.set("closed", "1");
  }
  const search = query.toString();
  return `#/${path}${search ? `?${search}` : ""}`;
}

export function go(route: KnownRoute): void {
  location.hash = hrefTo(route);
}

/**
 * The addresses behind this one in the browser's history, oldest first. Each entry is given its own as soon as it is
 * seen, so that one without is new.
 */
const behind = (): string[] => {
  const state: unknown = history.state;
  return Array.isArray(state) ? state : [];
};

/** The address that this one was reached from in this tab, if there is one. Those that begin with `past` do not count. */
export const cameFrom = (past?: string): string | undefined =>
  behind().findLast((href) => past === undefined || !href.startsWith(past));

/**
 * Closes what lies on top, to the address under it. Where that is behind this one in the history it goes back there, so
 * that the browser's own back button does not open again what was just closed.
 */
export function retreat(href: string): void {
  const trail = behind();
  const found = trail.lastIndexOf(href);
  if (found >= 0) {
    history.go(found - trail.length);
    return;
  }
  swap(href);
}

/** Puts another address in the place of this one. Not `location.replace`, which leaves an entry that looks new. */
export function swap(href: string): void {
  history.replaceState(history.state, "", href);
  dispatchEvent(new HashChangeEvent("hashchange"));
}

/** How the address of every text begins that is on a page of its own. */
export const OUTBOX = "#/outbox/";

/** The section that a view belongs to, for the navigation. */
export function sectionOf(route: Route): Section | null {
  switch (route.view) {
    case "ticket":
    case "file":
      return "board";
    case "walkthrough":
      return "walkthroughs";
    case "outbox": {
      // It has none of its own, and stays in the one that it was opened from.
      const from = parseRoute(cameFrom(OUTBOX) ?? "");
      return from.view === "outbox" ? "board" : sectionOf(from);
    }
    case "unknown":
      return null;
    default:
      return route.view;
  }
}

export function useRoute(): Route {
  const [hash, setHash] = useState(() => location.hash);
  // Not `useEffect`: that listens only after the first paint and misses an address that changes before it.
  useLayoutEffect(() => {
    // The first entry of a tab has none yet.
    if (history.state === null) history.replaceState([], "");
    let trail = behind();
    let shown = location.href;
    const read = (event: HashChangeEvent) => {
      // An entry that is new has no state yet. One that the browser went back or forward to has its own.
      if (history.state === null && event.oldURL) {
        history.replaceState([...trail, new URL(event.oldURL).hash].slice(-20), "");
      }
      trail = behind();
      shown = location.href;
      setHash(location.hash);
    };
    // A link to the address that is open takes the entry's state away, and changes no hash.
    const restore = () => {
      if (history.state === null && location.href === shown) history.replaceState(trail, "");
    };
    window.addEventListener("hashchange", read);
    window.addEventListener("popstate", restore);
    return () => {
      window.removeEventListener("hashchange", read);
      window.removeEventListener("popstate", restore);
    };
  }, []);
  return useMemo(() => parseRoute(hash), [hash]);
}
