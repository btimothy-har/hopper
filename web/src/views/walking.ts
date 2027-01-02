// A trial, never merged. What the parts of a walkthrough's page share.
import { createContext } from "preact";
import { useContext } from "preact/hooks";
import { hrefTo } from "../route";
import type { KeptWalk, Place, Walk } from "../walkthrough";

/** A place that is being chosen. `anchor` is the one that was pressed first. */
export type Chosen = Place & { anchor?: string };

/** How many places a letter fits in a thing, over all of its versions. */
export type Found = Record<string, number>;

export interface Open {
  walk: Walk;
  kept: KeptWalk;
  /** Where a note is being written. */
  writing: Chosen | null;
  write: (place: Chosen | null) => void;
  /** What is in the field now. It goes along when other places are chosen. */
  words: { current: string };
  /** The letter that was pressed last. Pressing it again is another `count`. */
  pointed: { letter: string; count: number } | null;
  /** A thing says which of its letters it found. */
  tell: (thing: string, found: Found) => void;
  focus: string | undefined;
}

export const Walking = createContext<Open | null>(null);

export function useWalking(): Open {
  const open = useContext(Walking);
  if (!open) throw new Error("This belongs on the page of a walkthrough.");
  return open;
}

export const toStop = (id: string, at: number | string, focus?: string) =>
  hrefTo({ view: "walkthrough", id, at: `${at}`, ...(focus ? { focus } : {}) });

export const many = (count: number, one: string) => `${count} ${count === 1 ? one : `${one}s`}`;

/**
 * Chooses places of something that is a list: the first press takes one, and the next all up to another. `place` says
 * what the chosen ones are called.
 */
export function useChoosing(on: string, keys: string[], place: (keys: string[]) => Place) {
  const { kept, writing, write } = useWalking();
  const between = (a: string | undefined, b: string | undefined) => {
    const [from, to] = [keys.indexOf(a ?? ""), keys.indexOf(b ?? "")].sort((x, y) => x - y);
    return from === undefined || from < 0 ? [] : keys.slice(from, (to ?? from) + 1);
  };
  const mine = writing?.on === on ? writing : null;
  const chosen = mine ? between(mine.first, mine.last) : [];
  const noted = kept.notes
    .filter((one) => one.place.on === on)
    .flatMap(({ place: { first, last } }) => between(first, last));
  const take = (all: string[], anchor: string | undefined) => {
    if (kept.went || all.length === 0) return;
    write({ ...place(all), ...(anchor ? { anchor } : {}) });
  };
  return {
    chosen,
    noted,
    choose: (key: string) => {
      const all = mine?.anchor && keys.includes(mine.anchor) ? between(mine.anchor, key) : [key];
      take(all, all.length > 1 || mine?.anchor === key ? mine?.anchor : key);
    },
    stretch: (by: -1 | 1) => {
      const first = keys.indexOf(chosen[0] ?? "") + (by < 0 ? -1 : 0);
      const last = keys.indexOf(chosen.at(-1) ?? "") + (by > 0 ? 1 : 0);
      if (first < 0 || last >= keys.length) return;
      take(keys.slice(first, last + 1), keys[by < 0 ? last : first]);
    },
  };
}
