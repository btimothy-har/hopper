import { createContext, type RefObject } from "preact";
import { useContext, useEffect, useRef } from "preact/hooks";

/** Where the letters of one thing stand: the words at the place of each. */
export type LetterPlaces = ReadonlyMap<string, string>;

/** What the words of a stop and the things beside them know of each other. */
export interface Lettering {
  /** The letter that was pressed last. Pressing it again is another `count`. */
  pointed: { letter: string; count: number } | null;
  /** A thing says where its letters stand, once it is drawn. */
  tell: (thing: number, places: LetterPlaces) => void;
}

export const LetteringContext = createContext<Lettering>({ pointed: null, tell: () => {} });
export const useLettering = () => useContext(LetteringContext);

/** A letter at its place. Pressing it in the words leads here, also for whoever uses the keyboard or a screen reader. */
const Letter = ({ letter }: { letter: string }) => (
  <span
    class="letter"
    role="img"
    aria-label={`Letter ${letter}`}
    data-letter={letter}
    tabIndex={-1}
  >
    {letter}
  </span>
);

export const Letters = ({ of = [] }: { of?: string[] | undefined }) =>
  of.length > 0 ? (
    <span class="letters">
      {of.map((letter) => (
        <Letter key={letter} letter={letter} />
      ))}
    </span>
  ) : null;

/** Lights a place up, which a second press does again. */
function light(place: Element): void {
  place.classList.remove("lit");
  // Reading it makes the browser start the same animation anew.
  place.getBoundingClientRect();
  place.classList.add("lit");
}

/**
 * Goes to a letter that was pressed, if it is one of this thing. `show` brings it on the page where it is not there yet,
 * such as in another version.
 */
export function usePointed(
  thing: number,
  has: (letter: string) => boolean,
  show: (letter: string) => void = () => {},
): RefObject<HTMLElement | null> {
  const { pointed } = useLettering();
  const root = useRef<HTMLElement>(null);
  // biome-ignore lint/correctness/useExhaustiveDependencies: once for each press
  useEffect(() => {
    if (!pointed || !has(pointed.letter)) return;
    show(pointed.letter);
    // The thing is drawn again first.
    const next = requestAnimationFrame(() => {
      const found = root.current?.querySelectorAll<HTMLElement>(
        `[data-letter="${pointed.letter}"]`,
      );
      for (const one of found ?? []) light(one.closest("[data-place]") ?? one);
      // The same letter may be in two things. Both light up, and the first one is gone to.
      const first = document.querySelector<HTMLElement>(`[data-letter="${pointed.letter}"]`);
      if (!first || !root.current?.contains(first)) return;
      first.focus({ preventScroll: true });
      first.scrollIntoView({ block: "center", behavior: "smooth" });
    });
    return () => cancelAnimationFrame(next);
  }, [pointed, thing]);
  return root;
}
