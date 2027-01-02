import type { RefObject } from "preact";
import { useLayoutEffect, useState } from "preact/hooks";
import type { OpenText } from "../../route";

// A text moves between the panel and its page, and what is open and where the person is moves along.

const kept = new Map<string, unknown>();

/** As `useState`, and still there when the same text is drawn somewhere else. */
export function useKept<T>(name: string, first: T): [T, (next: T) => void] {
  const [value, setValue] = useState<T>(() => (kept.has(name) ? (kept.get(name) as T) : first));
  return [
    value,
    (next) => {
      kept.set(name, next);
      setValue(next);
    },
  ];
}

/** Names a text among those of all worksites. */
export const keyOf = ({ worksite, number }: OpenText) => `${number}:${worksite}`;

const STOPS = ".out > *, .out [data-place]";

/** Where the person is in a text, by what stands at the top: the page is wider than the panel, so its lines differ. */
interface Spot {
  text: string;
  index: number;
  /** How much of that is above the top, from 0 to 1. */
  above: number;
}
let left: Spot | null = null;

/** Called right before a text is opened up, or put back to the side. */
export function leave(text: OpenText): void {
  left = null;
  const scroller = document.querySelector(".outbox .page-body");
  if (!scroller || scroller.scrollTop === 0) return;
  const top = scroller.getBoundingClientRect().top;
  const stops = [...scroller.querySelectorAll(STOPS)];
  // The last one that begins above the top is the innermost one there.
  const across = stops.findLastIndex((stop) => {
    const box = stop.getBoundingClientRect();
    return box.top <= top && box.bottom > top;
  });
  const index =
    across < 0 ? stops.findIndex((stop) => stop.getBoundingClientRect().top > top) : across;
  const box = stops[index]?.getBoundingClientRect();
  if (!box) return;
  left = { text: keyOf(text), index, above: Math.max(0, (top - box.top) / box.height) };
}

/** Goes on where the person was when the text was opened up, or put back to the side. */
export function useArrival(text: string, root: RefObject<HTMLElement | null>): void {
  useLayoutEffect(() => {
    const spot = left;
    left = null;
    const scroller = root.current?.closest(".page-body");
    if (!scroller || spot?.text !== text) return;
    const box = scroller.querySelectorAll(STOPS)[spot.index]?.getBoundingClientRect();
    if (!box) return;
    scroller.scrollTop += box.top + box.height * spot.above - scroller.getBoundingClientRect().top;
  }, [text, root]);
}
