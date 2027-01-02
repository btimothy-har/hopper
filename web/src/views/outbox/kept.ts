import type { RefObject } from "preact";
import { useLayoutEffect, useState } from "preact/hooks";

// A text moves between the panel and its page, and everything half done moves along.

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

const STOPS = ".out > *, .out [data-place]";

/** Where the person is in a text, by what stands at the top: its width is another one on the page. */
interface Spot {
  id: number;
  index: number;
  /** How much of that is above the top, from 0 to 1. */
  part: number;
}
let left: Spot | null = null;

/** Called right before a text is made bigger or smaller. */
export function leave(id: number): void {
  const scroller = document.querySelector(".outbox .page-body");
  if (!scroller || scroller.scrollTop === 0) return;
  const top = scroller.getBoundingClientRect().top;
  const stops = [...scroller.querySelectorAll(STOPS)];
  // The last one that begins above the top is the innermost one there.
  const index = stops.findLastIndex((stop) => {
    const box = stop.getBoundingClientRect();
    return box.top <= top && box.bottom > top;
  });
  const found =
    index < 0 ? stops.findIndex((stop) => stop.getBoundingClientRect().top > top) : index;
  const box = stops[found]?.getBoundingClientRect();
  if (box) left = { id, index: found, part: Math.max(0, (top - box.top) / box.height) };
}

/** Goes on where the person was when the text was made bigger or smaller. */
export function useArrival(id: number, root: RefObject<HTMLElement | null>): void {
  useLayoutEffect(() => {
    const spot = left;
    left = null;
    const scroller = root.current?.closest(".page-body");
    if (!scroller || spot?.id !== id) return;
    const box = scroller.querySelectorAll(STOPS)[spot.index]?.getBoundingClientRect();
    if (!box) return;
    scroller.scrollTop += box.top + box.height * spot.part - scroller.getBoundingClientRect().top;
    // What is being written stays in sight.
    scroller.querySelector(".comment-editor")?.scrollIntoView({ block: "nearest" });
  }, [id, root]);
}
