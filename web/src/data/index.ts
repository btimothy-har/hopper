import { useCallback, useLayoutEffect, useState } from "preact/hooks";
import { newKey } from "../drafts";
import type { AgentId, EditSettings, Routine, WorksiteKey } from "../wire";
import { ApiError, createApi, createRequest, isUnreachable, type Query, queries } from "./api";
import { Cache, type Held } from "./cache";
import { Connection, type FeedStatus } from "./connection";
import { SharedFeed, type TabChannel } from "./feed";

export { isGone, isUnreachable, mayBeLost, queries, walkthroughFile } from "./api";
export type { FeedStatus } from "./connection";

/** A value that components can follow. */
class Followed<T> {
  private readonly listeners = new Set<() => void>();
  constructor(private value: T) {}

  get = (): T => this.value;

  set = (value: T): void => {
    if (value === this.value) return;
    this.value = value;
    for (const listener of [...this.listeners]) listener();
  };

  follow = (listener: () => void): (() => void) => {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  };
}

function useFollowed<T>(followed: Followed<T>): T {
  const [value, setValue] = useState(followed.get);
  useLayoutEffect(() => {
    const read = () => setValue(followed.get);
    read();
    return followed.follow(read);
  }, [followed]);
  return value;
}

/** `unknown` until the server has said who this is. */
export type SignIn = "unknown" | "in" | "out";

const signIn = new Followed<SignIn>("unknown");
const feedStatus = new Followed<FeedStatus>("connecting");

const request = createRequest(
  (path, init) => fetch(path, init),
  () => signIn.set("out"),
);
export const api = createApi(request);
export const cache = new Cache((path, as) => request("GET", path, undefined, as));

const feed = new SharedFeed(
  newKey(),
  {
    onStatus: (status) => {
      feedStatus.set(status);
      if (status === "signed_out") signIn.set("out");
    },
    onReset: () => cache.reset(),
    // Every address that names a worksite may name another folder now.
    onChange: (change) =>
      change.type === "worksite_changed" ? cache.reset() : cache.changed(change),
  },
  {
    connection: (listener) => new Connection((path, init) => fetch(path, init), listener),
    channel: () =>
      typeof BroadcastChannel === "function"
        ? (new BroadcastChannel("hopper:feed") as unknown as TabChannel)
        : null,
  },
);

/** Reads again what a write to a ticket altered. The feed says so too, but it may be down. */
export const ticketsMoved = (worksite: WorksiteKey) =>
  cache.changed({ id: 0, at: 0, worksite, type: "ticket_moved", number: 0, state: "new" });

/** The same for a worksite that was changed. Every answer may be another one then, as the feed takes it too. */
export const worksitesMoved = () => cache.reset();

/** The same for something that was done to an agent. */
export const agentMoved = (worksite: WorksiteKey, agent_id: AgentId) =>
  cache.changed({ id: 0, at: 0, worksite, type: "agent_changed", agent_id });

export const useSignIn = () => useFollowed(signIn);
export const useFeedStatus = () => useFollowed(feedStatus);

/** Asks the server whether this browser is signed in. Rejects when the server does not answer. */
export async function checkSignIn(): Promise<void> {
  try {
    await request("GET", "/api/v1/me");
    signIn.set("in");
  } catch (error) {
    if (signIn.get() !== "out") throw error;
  }
}

/** What the sign-in link that opened this page carries, until the server has answered to it. */
let link: string | null = null;
let hasFailedLink = false;
let arriving: Promise<void> | null = null;

/** Takes a sign-in link out of the address, and out of the browser's history with it. `arrive` hands it in. */
export function takeLink(): void {
  if (location.pathname !== "/sign-in") return;
  link = new URLSearchParams(location.hash.slice(1)).get("t") ?? "";
  history.replaceState(null, "", "/");
}

/** Whether the page was opened by a link that did not work. Says so once. */
export function takeFailedLink(): boolean {
  const has = hasFailedLink;
  hasFailedLink = false;
  return has;
}

/** Hands in the link that opened the page, if one did, and finds out whether this browser is signed in. */
export function arrive(): Promise<void> {
  arriving ??= handIn().finally(() => {
    arriving = null;
  });
  return arriving;
}

async function handIn(): Promise<void> {
  if (link !== null) {
    try {
      await api.signInByLink({ token: link });
      link = null;
      signIn.set("in");
      return;
    } catch (error) {
      // Kept for another try.
      if (isUnreachable(error)) throw error;
      link = null;
      hasFailedLink = true;
    }
  }
  await checkSignIn();
  // Whoever is in needs no link, and is not to hear of this one after signing out.
  if (signIn.get() === "in") hasFailedLink = false;
}

/** Signs this browser in with a code from a terminal. */
export async function signInWith(code: string): Promise<void> {
  await api.signIn({ code });
  signIn.set("in");
}

export async function signOut(): Promise<void> {
  await api.signOut();
  signIn.set("out");
}

/**
 * Saves, and shows what the server then has. Answers with the version of that. When somebody else was faster, it reads
 * what they left.
 */
export async function saveSettings(change: EditSettings): Promise<string> {
  try {
    const now = await api.editSettings(change);
    cache.put(queries.settings(), now);
    return now.version;
  } catch (error) {
    if (isLate(error)) cache.again(queries.settings().path);
    throw error;
  }
}

/** Shows a worksite's routines as a write left them. The feed says so too, but it may be down. */
function putRoutines({ worksite, id }: Routine, now: Routine[]): void {
  const query = queries.routines(worksite);
  const held = cache.held(query).data;
  if (!held) return;
  cache.put(query, { routines: held.routines.flatMap((one) => (one.id === id ? now : [one])) });
}

export async function switchRoutine(routine: Routine, on: boolean): Promise<void> {
  putRoutines(routine, [await api.editRoutine(routine.id, { on })]);
}

export async function removeRoutine(routine: Routine): Promise<void> {
  await api.removeRoutine(routine.id);
  putRoutines(routine, []);
}

/** Whether something was changed by somebody else in the meantime. */
export const isLate = (error: unknown) => error instanceof ApiError && error.kind === "conflict";

/** Follows the server for as long as the caller is on the page. */
export function useFeed(): void {
  useLayoutEffect(() => {
    const hurry = () => {
      if (document.visibilityState === "visible") feed.hurry();
    };
    const stop = () => feed.stop();
    // A page that comes back from the browser's cache was stopped when it was left.
    const comeBack = (event: PageTransitionEvent) => {
      if (event.persisted) feed.start();
    };
    feed.start();
    document.addEventListener("visibilitychange", hurry);
    window.addEventListener("online", hurry);
    window.addEventListener("pagehide", stop);
    window.addEventListener("pageshow", comeBack);
    return () => {
      document.removeEventListener("visibilitychange", hurry);
      window.removeEventListener("online", hurry);
      window.removeEventListener("pagehide", stop);
      window.removeEventListener("pageshow", comeBack);
      feed.stop();
      cache.clear();
    };
  }, []);
}

export interface Answer<T> extends Held<T> {
  retry: () => void;
}

/** What the server says, kept up to date. `null` asks nothing. */
export function useQuery<T>(query: Query<T> | null): Answer<T> {
  const [, redraw] = useState({});
  const path = query?.path ?? null;
  // biome-ignore lint/correctness/useExhaustiveDependencies: a query is new on each draw, and its path says which it is
  useLayoutEffect(() => (query ? cache.watch(query, () => redraw({})) : undefined), [path]);
  const retry = useCallback(() => {
    if (path) cache.again(path);
  }, [path]);
  return { ...(query ? cache.held(query) : { data: undefined, error: null }), retry };
}

/** The same for several at once, in their order. */
export function useQueries<T>(all: Query<T>[]): Answer<T>[] {
  const [, redraw] = useState({});
  const paths = all.map(({ path }) => path).join(" ");
  // biome-ignore lint/correctness/useExhaustiveDependencies: as in `useQuery`
  useLayoutEffect(() => {
    const ends = all.map((query) => cache.watch(query, () => redraw({})));
    return () => {
      for (const end of ends) end();
    };
  }, [paths]);
  return all.map((query) => ({
    ...cache.held(query),
    retry: () => cache.again(query.path),
  }));
}
