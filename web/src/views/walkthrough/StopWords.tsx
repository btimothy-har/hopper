import { useCallback } from "preact/hooks";
import { Markdown } from "../../markdown";
import type { WorksiteKey } from "../../wire";

/**
 * The words of a stop. A letter that begins a paragraph stands beside it, and any other where it is. Pressing one goes
 * to its place. A letter without a place stays the words that it is.
 */
export function StopWords({
  text,
  worksite,
  placeOf,
  onPoint,
}: {
  text: string;
  worksite: WorksiteKey | null;
  /** What stands at the place of a letter, or nothing where it has none. */
  placeOf: (letter: string) => string | undefined;
  onPoint: (letter: string) => void;
}) {
  const button = useCallback(
    (letter: string) => {
      const place = placeOf(letter);
      if (place === undefined) return null;
      return (
        <button
          type="button"
          class="letter"
          aria-label={place ? `Letter ${letter}, at ${place}` : `Letter ${letter}`}
          onClick={() => onPoint(letter)}
        >
          {letter}
        </button>
      );
    },
    [placeOf, onPoint],
  );
  // A block of code may have empty lines in it.
  const paragraphs = text.includes("```") ? [text] : text.split(/\n\s*\n/);
  return (
    <div class="stop-words">
      {paragraphs.map((paragraph, index) => {
        const [, letter, rest = ""] = /^\**\(([A-Z])\)\**\s*([\s\S]*)$/.exec(paragraph) ?? [];
        const leads = letter === undefined ? null : button(letter);
        return (
          <div key={index} class={leads ? "stop-paragraph lettered" : "stop-paragraph"}>
            {leads}
            <Markdown text={leads ? rest : paragraph} worksite={worksite} letter={button} />
          </div>
        );
      })}
    </div>
  );
}
