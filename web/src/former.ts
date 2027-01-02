import type { KnownRoute, Route } from "./route";
import type { WorksiteKey, WorksitesResponse } from "./wire";

// The folder of a worksite can be changed, and addresses and this browser's storage name worksites by their folder.

/** The folder that a worksite has now, for one that may name a folder it had. */
export function folderNow(
  { worksites, inactive }: WorksitesResponse,
  folder: WorksiteKey,
): WorksiteKey {
  const all = [...worksites, ...inactive];
  if (all.some(({ key }) => key === folder)) return folder;
  return all.find(({ former }) => former.includes(folder))?.key ?? folder;
}

/** The same for the text that is open beside a page. */
function outboxNow(known: WorksitesResponse, route: Route): Route {
  if (!("outbox" in route) || !route.outbox || route.outbox === "list") return route;
  const worksite = folderNow(known, route.outbox.worksite);
  if (worksite === route.outbox.worksite) return route;
  return { ...route, outbox: { ...route.outbox, worksite } };
}

/** The same page under the folder of now. It is the same object where nothing is different. */
export function routeNow(known: WorksitesResponse, asked: Route): Route {
  const route = outboxNow(known, asked);
  const named =
    route.view === "channels"
      ? route.ticket?.worksite
      : "worksite" in route
        ? route.worksite
        : undefined;
  if (!named) return route;
  const worksite = folderNow(known, named);
  if (worksite === named) return route;
  if (route.view === "channels" && route.ticket) {
    return { ...route, ticket: { ...route.ticket, worksite } };
  }
  return { ...route, worksite } as KnownRoute;
}

/** What is stored under a worksite's folder: the whole rest of the name, or the folder and then a ticket's number. */
const FOLDED = "hopper:folded:";
const OF_TICKETS = ["hopper:draft:act:", "hopper:draft:assign:"];

function nameNow(name: string, old: WorksiteKey, now: WorksiteKey): string | null {
  if (name === FOLDED + old) return FOLDED + now;
  for (const start of OF_TICKETS) {
    const number = name.startsWith(`${start}${old}:`) && name.slice(start.length + old.length + 1);
    if (number && /^\d+$/.test(number)) return `${start}${now}:${number}`;
  }
  return null;
}

/** Keeps what this browser remembers of a worksite when that has another folder. */
export function takeAlong({ worksites, inactive }: WorksitesResponse): void {
  const moved = [...worksites, ...inactive].filter(({ former }) => former.length > 0);
  if (moved.length === 0) return;
  try {
    const names = Array.from({ length: localStorage.length }, (_, at) => localStorage.key(at));
    for (const { key, former } of moved) {
      for (const name of names) {
        if (name === null) continue;
        const next = former.map((old) => nameNow(name, old, key)).find((one) => one !== null);
        if (!next) continue;
        const value = localStorage.getItem(name) ?? "";
        // What was written since the change is newer.
        if (localStorage.getItem(next) === null) localStorage.setItem(next, value);
        localStorage.removeItem(name);
      }
    }
  } catch {
    // A browser can refuse storage. Then nothing is remembered there.
  }
}
