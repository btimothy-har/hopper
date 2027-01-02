import { Fragment } from "preact";
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "preact/hooks";
import { type Drawing, drawDiagram } from "../../walkthrough/diagram";
import { linesOf, type Marks, type Place } from "../../walkthrough/places";
import { Letters } from "./letters";
import { useChoosing } from "./Places";
import { type Of, Shown, useWidth } from "./Shown";
import { TextThing } from "./TextThing";

interface Spot {
  key: string;
  letters: string[];
  /** Whether it is commented on, or is about to be. */
  look: string | undefined;
  left: number;
  top: number;
  width: number;
  height: number;
}

/** Smaller than this its words cannot be read, so then it is pushed along. */
const LEAST = 0.72;

/** The drawings of all versions. Nothing until all are here, and `null` for one that cannot be drawn. */
function useDrawings(texts: string[], width: number): (Drawing | null)[] | null {
  const [drawings, setDrawings] = useState<(Drawing | null)[] | null>(null);
  // Only the first width counts: a drawing that turned around under the person's hand would be worse than one that is
  // pushed along.
  const [first, setFirst] = useState(0);
  if (first === 0 && width > 0) setFirst(width);
  useEffect(() => {
    if (first === 0) return;
    let isGone = false;
    Promise.all(texts.map((text) => drawDiagram(text, first))).then(
      (drawn) => !isGone && setDrawings(drawn),
    );
    return () => {
      isGone = true;
    };
  }, [texts, first]);
  return drawings;
}

/** Mermaid, or its text where it cannot be drawn. */
export function DiagramThing({
  id,
  thing,
  texts,
}: {
  id: string;
  thing: Of<"diagram">;
  texts: string[];
}) {
  const { frame, width } = useWidth();
  const drawings = useDrawings(texts, width);
  const places = useMemo(
    () => drawings?.map((drawing, index) => drawing?.places ?? linesOf(texts[index] ?? "")) ?? null,
    [drawings, texts],
  );
  return (
    <div ref={frame}>
      <Shown id={id} thing={thing} places={places}>
        {({ at, places, marks }) => {
          const drawing = drawings?.[at];
          if (drawing) return <Diagram drawing={drawing} places={places} marks={marks} />;
          return <TextThing places={places} marks={marks} other={undefined} />;
        }}
      </Shown>
    </div>
  );
}

function Diagram({ drawing, places, marks }: { drawing: Drawing; places: Place[]; marks: Marks }) {
  const { lookOf } = useChoosing();
  const holder = useRef<HTMLDivElement>(null);
  const [spots, setSpots] = useState<Spot[]>([]);
  useLayoutEffect(() => {
    const box = holder.current;
    if (!box) return;
    const { svg } = drawing;
    const { width, height } = svg.viewBox.baseVal;
    svg.setAttribute("width", `${width}`);
    svg.setAttribute("height", `${height}`);
    svg.style.width = `max(${Math.round(width * LEAST)}px, min(100%, ${Math.round(width)}px))`;
    svg.style.maxWidth = "none";
    svg.style.height = "auto";
    box.replaceChildren(svg);
    const put = () => {
      const from = box.getBoundingClientRect();
      const found = places.flatMap(({ key }) => {
        const [letters, look] = [marks.get(key) ?? [], lookOf(key)];
        if (letters.length === 0 && !look) return [];
        const part = svg.querySelector(`[data-key="${key}"]`)?.getBoundingClientRect();
        if (!part) return [];
        const { width, height } = part;
        const [left, top] = [part.left - from.left, part.top - from.top];
        return [{ key, letters, look, left, top, width, height }];
      });
      setSpots(found);
    };
    put();
    // In a frame of its own, since a letter that moves may change the size again.
    let next = 0;
    const observer = new ResizeObserver(() => {
      cancelAnimationFrame(next);
      next = requestAnimationFrame(put);
    });
    observer.observe(svg);
    return () => {
      observer.disconnect();
      // Else it would take the letters of the next drawing away.
      cancelAnimationFrame(next);
    };
  }, [drawing, places, marks, lookOf]);
  return (
    <div class="diagram">
      <div class="diagram-drawn">
        <div ref={holder} />
        {spots.map(({ key, letters, look, left, top, width, height }) => (
          <Fragment key={key}>
            {look && (
              <span
                class={`diagram-box ${look}`}
                style={{
                  left: `${left}px`,
                  top: `${top}px`,
                  width: `${width}px`,
                  height: `${height}px`,
                }}
              />
            )}
            {letters.length > 0 && (
              <span
                class="diagram-letters"
                data-place={key}
                style={{ left: `${left + width}px`, top: `${top}px` }}
              >
                <Letters of={letters} />
              </span>
            )}
          </Fragment>
        ))}
      </div>
    </div>
  );
}
