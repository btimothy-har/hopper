import { useLayoutEffect, useRef, useState } from "preact/hooks";
import type { Drawing } from "../../walkthrough/diagram";
import type { Marks } from "../../walkthrough/places";
import { Letters } from "./letters";

interface Spot {
  key: string;
  letters: string[];
  left: number;
  top: number;
}

/** Smaller than this its words cannot be read, so then it is pushed along. */
const LEAST = 0.72;

export function DiagramThing({ drawing, marks }: { drawing: Drawing; marks: Marks }) {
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
      const found = [...marks].flatMap(([key, letters]) => {
        const part = svg.querySelector(`[data-key="${key}"]`)?.getBoundingClientRect();
        return part
          ? [{ key, letters, left: part.right - from.left, top: part.top - from.top }]
          : [];
      });
      setSpots(found);
    };
    put();
    // In a frame of its own, since a letter that moves may change the size again.
    const observer = new ResizeObserver(() => requestAnimationFrame(put));
    observer.observe(svg);
    return () => observer.disconnect();
  }, [drawing, marks]);
  return (
    <div class="diagram">
      <div class="diagram-drawn">
        <div ref={holder} />
        {spots.map(({ key, letters, left, top }) => (
          <span
            key={key}
            class="diagram-letters"
            data-place={key}
            style={{ left: `${left}px`, top: `${top}px` }}
          >
            <Letters of={letters} />
          </span>
        ))}
      </div>
    </div>
  );
}
