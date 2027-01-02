import { linesOf, type Marks, type Place } from "../../walkthrough/places";
import { LineRow } from "./LineRow";

/** Output, a log, or whatever could not be drawn. Its lines stay whole, since what stands under each other belongs
 * together. Lines that the version before does not have are marked. */
export function TextThing({
  places,
  marks,
  other,
}: {
  places: Place[];
  marks: Marks;
  /** The text of the version that this one is compared with. */
  other: string | undefined;
}) {
  const others = new Set(other === undefined ? [] : linesOf(other).map(({ text }) => text));
  const same = places.filter(({ text }) => others.has(text)).length;
  // Where nearly all differs, marking it says nothing.
  const compares = same > places.length / 3;
  return (
    <div class="lines whole">
      <div class="whole-lines">
        {places.map(({ key, number = 0, text }, index) => (
          <LineRow
            key={key}
            place={key}
            isFirst={index === 0}
            number={number}
            text={text}
            look={compares && text.trim() && !others.has(text) ? "differs" : undefined}
            letters={marks.get(key)}
          />
        ))}
      </div>
    </div>
  );
}
