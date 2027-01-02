import type { RefObject } from "preact";
import { useLayoutEffect, useState } from "preact/hooks";
import type { OpenText } from "../../route";
import type { TextVersion } from "../../wire";

// A text moves between the panel and its page, and what is open and where the person is moves along.

const kept = new Map<string, unknown>();

/** As `useState`, and still there when the same text is drawn somewhere else. Another name has a value of its own. */
export function useKept<T>(name: string, first: T): [T, (next: T) => void] {
  const [, redraw] = useState({});
  return [
    kept.has(name) ? (kept.get(name) as T) : first,
    (next) => {
      kept.set(name, next);
      redraw({});
    },
  ];
}

/** Names a text among those of all worksites. */
export const keyOf = ({ worksite, number }: OpenText) => `${number}:${worksite}`;

/** From the outside in. The smaller they are, the less it matters that the page and the panel break lines elsewhere. */
const STOPS =
  ".out > *, .out .markdown > *, .out [data-place], .remark > *, .out .line, .out .comment, .paper-edit";

/** Where the person is in a text, by what stands at the top: the page is wider than the panel, so its lines differ. */
interface Spot {
  text: string;
  /** The version that they read. */
  version: number;
  /** Nothing where they are at its very beginning. */
  at: {
    index: number;
    /** How much of that is above the top, from 0 to 1. */
    above: number;
  } | null;
}
let left: Spot | null = null;

/** Which version of each text is on the screen. */
const reading = new Map<string, number>();

/**
 * The version that the person reads. A newer one does not come up by itself, since they would say yes to something else
 * than they read. Opening a text anew shows the newest.
 */
export function useReading(
  text: string,
  versions: TextVersion[],
): [TextVersion | undefined, (version: number) => void] {
  const [chosen, choose] = useState(() => (left?.text === text ? left.version : null));
  const newest = versions.at(-1);
  const read = versions.find(({ number }) => number === chosen) ?? newest;
  const number = read?.number;
  useLayoutEffect(() => {
    if (number === undefined) return;
    reading.set(text, number);
    choose(number);
  }, [text, number]);
  return [read, choose];
}

/** Called right before a text is opened up, or put back to the side. */
export function leave(text: OpenText): void {
  const name = keyOf(text);
  const version = reading.get(name) ?? 0;
  left = { text: name, version, at: null };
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
  left = { text: name, version, at: { index, above: Math.max(0, (top - box.top) / box.height) } };
}

/** Goes on where the person was when the text was opened up, or put back to the side. */
export function useArrival(text: string, root: RefObject<HTMLElement | null>): void {
  useLayoutEffect(() => {
    const spot = left;
    left = null;
    const scroller = root.current?.closest(".page-body");
    if (!scroller || spot?.text !== text) return;
    // A comment that is being written has brought itself into sight by now, wherever the person was.
    scroller.scrollTop = 0;
    if (!spot.at) return;
    const { index, above } = spot.at;
    const box = scroller.querySelectorAll(STOPS)[index]?.getBoundingClientRect();
    if (!box) return;
    scroller.scrollTop = box.top + box.height * above - scroller.getBoundingClientRect().top;
  }, [text, root]);
}
