import { walkthroughFile } from "../../data";
import type { Marks, Place } from "../../walkthrough/places";
import type { PictureStep } from "../../wire";
import { Letters } from "./letters";
import { useChoosing } from "./Places";
import { useFrom } from "./source";

/** One picture, or several steps side by side. Where they do not fit, the next one peeks in. */
export function PicturesThing({
  pictures,
  places,
  marks,
}: {
  pictures: PictureStep[];
  places: Place[];
  marks: Marks;
}) {
  const { worksite, number } = useFrom();
  const { lookOf } = useChoosing();
  return (
    <ol class={pictures.length > 1 ? "pictures" : "pictures single"}>
      {pictures.map(({ file, text }, index) => {
        const key = places[index]?.key ?? "";
        return (
          <li key={key} data-place={key} class={lookOf(key)}>
            <figure>
              <img src={walkthroughFile(worksite, number, file)} alt={text || file} />
              <figcaption>
                {text} <Letters of={marks.get(key)} />
              </figcaption>
            </figure>
          </li>
        );
      })}
    </ol>
  );
}
