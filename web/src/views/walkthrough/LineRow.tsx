import type { ComponentChildren } from "preact";
import { Letters } from "./letters";
import { useChoosing } from "./Places";

const TAB = "    ";

/** A line of code or output, with its number and its letters. What does not fit goes on a little further in. */
export function LineRow({
  number,
  text,
  look,
  sign,
  letters,
  place,
  isFirst = false,
  children,
}: {
  number: number;
  text: string;
  look?: string | undefined;
  /** Of a change: what happened to the line. */
  sign?: string;
  letters?: string[] | undefined;
  /** The key of the place that it is. */
  place: string;
  /** The Tab key comes to the first line, and the arrow keys go on from there. */
  isFirst?: boolean;
  /** The text with its colours. Without them it stands as it is. */
  children?: ComponentChildren;
}) {
  const spaced = text.replace(/\t/g, TAB);
  const indent = spaced.length - spaced.trimStart().length + 2;
  const { lookOf, under } = useChoosing();
  const looks = ["line", look, lookOf(place), letters && "lettered"].filter(Boolean).join(" ");
  return (
    <>
      <div class={looks} data-place={place}>
        <button
          type="button"
          class="place-button line-number"
          aria-label={`Comment on ${sign === "-" ? "removed line" : "line"} ${number}`}
          aria-keyshortcuts="ArrowUp ArrowDown"
          tabIndex={isFirst ? 0 : -1}
        >
          {number}
        </button>
        {sign !== undefined && <span class="line-sign">{sign}</span>}
        <code style={{ paddingLeft: `${indent}ch`, textIndent: `-${indent}ch` }}>
          {children ?? (spaced || " ")}
        </code>
        <Letters of={letters} />
      </div>
      {under(place)}
    </>
  );
}
