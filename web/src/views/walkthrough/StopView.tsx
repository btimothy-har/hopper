import { useCallback, useMemo, useState } from "preact/hooks";
import type { Stop } from "../../walkthrough/things";
import type { WorksiteKey } from "../../wire";
import { type Lettering, LetteringContext, type LetterPlaces } from "./letters";
import { StopWords } from "./StopWords";
import { type Source, ThingView } from "./Thing";

const samePlaces = (a: LetterPlaces | undefined, b: LetterPlaces) =>
  a?.size === b.size && [...b].every(([letter, words]) => a.get(letter) === words);

/** One stop: its words, and beside them what they speak of. On a phone the things come under the words. */
export function StopView({
  stop,
  worksite,
  source,
}: {
  stop: Stop;
  worksite: WorksiteKey | null;
  source: Source;
}) {
  const [pointed, setPointed] = useState<Lettering["pointed"]>(null);
  /** Where the letters stand in each thing, as far as they are drawn. */
  const [told, setTold] = useState<Record<number, LetterPlaces>>({});
  const tell = useCallback<Lettering["tell"]>(
    (thing, places) =>
      setTold((all) => (samePlaces(all[thing], places) ? all : { ...all, [thing]: places })),
    [],
  );
  const placeOf = useCallback(
    (letter: string) =>
      Object.values(told)
        .find((places) => places.has(letter))
        ?.get(letter),
    [told],
  );
  const onPoint = useCallback(
    (letter: string) => setPointed((now) => ({ letter, count: (now?.count ?? 0) + 1 })),
    [],
  );
  const lettering = useMemo(() => ({ pointed, tell }), [pointed, tell]);
  return (
    <LetteringContext.Provider value={lettering}>
      <StopWords text={stop.words} worksite={worksite} placeOf={placeOf} onPoint={onPoint} />
      <div class="stop-things">
        {stop.show.map((thing, index) => (
          <ThingView key={index} thing={thing} at={index} source={source} />
        ))}
      </div>
    </LetteringContext.Provider>
  );
}
