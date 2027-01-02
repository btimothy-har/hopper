import type { Marks, Place } from "../../walkthrough/places";
import type { Picture } from "../../walkthrough/things";
import { Letters } from "./letters";

/** One picture, or several steps side by side. Where they do not fit, the next one peeks in. */
export function PicturesThing({
  pictures,
  places,
  marks,
  addressOf,
}: {
  pictures: Picture[];
  places: Place[];
  marks: Marks;
  addressOf: (file: string) => string;
}) {
  return (
    <ol class={pictures.length > 1 ? "pictures" : "pictures single"}>
      {pictures.map(({ file, text }, index) => {
        const key = places[index]?.key ?? "";
        return (
          <li key={key} data-place={key}>
            <figure>
              <img src={addressOf(file)} alt={text || file} />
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
