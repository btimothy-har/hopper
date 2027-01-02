import type { ComponentChildren } from "preact";
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "preact/hooks";
import { type Lettered, type Place, putLetters } from "../../walkthrough/places";
import type { Shown as Content, Thing } from "../../wire";
import { useLettering, usePointed } from "./letters";

/** A thing of one kind. */
export type Of<Kind extends Content["kind"]> = Extract<Thing, { kind: Kind }>;

/** What is now is what the person came for. Of other versions the first one is. */
const startsAt = (versions: Thing["versions"]) =>
  versions.length > 1 && /^(before|old)\b/i.test(versions[0]?.name ?? "") ? 1 : 0;

export interface Drawn extends Lettered {
  /** Which version is shown, from 0. */
  at: number;
  places: Place[];
}

/**
 * The frame of everything but code: what it is called, the switch between its versions, and the one that is chosen.
 * `places` has those of each version, once they are known.
 */
export function Shown({
  id,
  thing,
  places,
  children,
}: {
  id: string;
  thing: Thing;
  places: Place[][] | null;
  children: (drawn: Drawn) => ComponentChildren;
}) {
  const { versions } = thing;
  const { tell } = useLettering();
  const [at, setAt] = useState(() => startsAt(versions));
  const drawn = useMemo(
    () =>
      places?.map((all, index) => ({
        places: all,
        ...putLetters(all, versions[index]?.points ?? {}),
      })),
    [places, versions],
  );

  useEffect(() => {
    if (!drawn) return;
    const standing = new Map<string, string>();
    for (const { places, marks } of drawn) {
      for (const { key, text } of places) {
        for (const letter of marks.get(key) ?? []) {
          if (!standing.has(letter)) standing.set(letter, text.trim());
        }
      }
    }
    tell(id, standing);
  }, [drawn, id, tell]);

  const root = usePointed(
    (letter) => versions.some(({ points }) => letter in points),
    (letter) => {
      if (drawn?.[at]?.found.has(letter)) return;
      const other = drawn?.findLastIndex(({ found }) => found.has(letter)) ?? -1;
      if (other >= 0) setAt(other);
    },
  );

  const now = drawn?.[at];
  return (
    <section
      class="thing"
      aria-label={[thing.name, versions[at]?.name].filter(Boolean).join(", ")}
      ref={root}
    >
      <header>
        <div class="thing-name">
          <strong>{thing.name}</strong>
          {thing.from && <span class="quiet">{thing.from}</span>}
        </div>
        {versions.length > 1 && (
          <div class="tabs">
            {versions.map(({ name }, index) => (
              <button
                key={index}
                type="button"
                aria-pressed={index === at}
                onClick={() => setAt(index)}
              >
                {name || `Version ${index + 1}`}
              </button>
            ))}
          </div>
        )}
      </header>
      {now && children({ at, ...now })}
    </section>
  );
}

/** How much room there is for a drawing. */
export function useWidth() {
  const frame = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(0);
  useLayoutEffect(() => {
    const element = frame.current;
    if (!element) return;
    setWidth(element.clientWidth);
    // In a frame of its own, since what is drawn then may change the size again.
    const observer = new ResizeObserver(() =>
      requestAnimationFrame(() => setWidth(element.clientWidth)),
    );
    observer.observe(element);
    return () => observer.disconnect();
  }, []);
  return { frame, width };
}
