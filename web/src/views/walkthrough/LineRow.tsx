import type { ComponentChildren } from "preact";
import { Letters } from "./letters";

const TAB = "    ";

/** A line of code or output, with its number and its letters. What does not fit goes on a little further in. */
export function LineRow({
  number,
  text,
  look,
  sign,
  letters,
  place,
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
  /** The text with its colours. Without them it stands as it is. */
  children?: ComponentChildren;
}) {
  const spaced = text.replace(/\t/g, TAB);
  const indent = spaced.length - spaced.trimStart().length + 2;
  const looks = ["line", look, letters && "lettered"].filter(Boolean).join(" ");
  return (
    <div class={looks} data-place={place}>
      <span class="line-number">{number}</span>
      {sign !== undefined && <span class="line-sign">{sign}</span>}
      <code style={{ paddingLeft: `${indent}ch`, textIndent: `-${indent}ch` }}>
        {children ?? (spaced || " ")}
      </code>
      <Letters of={letters} />
    </div>
  );
}
