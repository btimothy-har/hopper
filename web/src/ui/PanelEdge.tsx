import { useEffect, useRef, useState } from "preact/hooks";
import { choosePanelWidth, showPanelWidth } from "../look";

/** How far an arrow key takes the edge, in rem. With Shift it goes further. */
const STEP = 1;
const LEAP = 4;

const inRem = (pixels: number) =>
  pixels / Number.parseFloat(getComputedStyle(document.documentElement).fontSize);

/**
 * The inner edge of a panel on the right, which sets how wide all of them are. The styles hold the width between its
 * limits, so what is kept is what the panel came to and not what was asked for. A phone has none.
 */
export function PanelEdge() {
  const edge = useRef<HTMLDivElement>(null);
  /** Where a drag began, and whether it has moved. */
  const drag = useRef<{ x: number; width: number; moved: boolean } | null>(null);
  const [share, setShare] = useState(0);
  const [dragged, setDragged] = useState(false);

  const panel = () => edge.current?.parentElement;
  const width = () => panel()?.getBoundingClientRect().width ?? 0;

  // What a screen reader is told: how much of the page the panel takes.
  useEffect(() => {
    const beside = edge.current?.parentElement;
    const split = beside?.parentElement;
    if (!beside || !split) return;
    const observer = new ResizeObserver(() => {
      if (split.clientWidth) setShare(Math.round((100 * beside.offsetWidth) / split.clientWidth));
    });
    observer.observe(beside);
    observer.observe(split);
    return () => observer.disconnect();
  }, []);

  const keep = () => choosePanelWidth(inRem(width()));
  const end = () => {
    if (drag.current?.moved) keep();
    drag.current = null;
    setDragged(false);
  };

  return (
    // biome-ignore lint/a11y/useSemanticElements: an `hr` is not something to take hold of
    <div
      ref={edge}
      class={dragged ? "panel-edge dragged" : "panel-edge"}
      role="separator"
      tabIndex={0}
      aria-label="Width of the panel"
      aria-orientation="vertical"
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={share}
      title="Drag to change the width. A double click gives the usual one back."
      onPointerDown={(event) => {
        if (event.button !== 0) return;
        // No text is selected on the way.
        event.preventDefault();
        event.currentTarget.focus({ preventScroll: true });
        event.currentTarget.setPointerCapture(event.pointerId);
        drag.current = { x: event.clientX, width: width(), moved: false };
        setDragged(true);
      }}
      onPointerMove={(event) => {
        const from = drag.current;
        if (!from || (!from.moved && event.clientX === from.x)) return;
        from.moved = true;
        showPanelWidth(inRem(from.width + from.x - event.clientX));
      }}
      onLostPointerCapture={end}
      onDblClick={() => choosePanelWidth(null)}
      onKeyDown={(event) => {
        if (event.key === "Enter") return choosePanelWidth(null);
        const way = event.key === "ArrowLeft" ? 1 : event.key === "ArrowRight" ? -1 : 0;
        if (!way || event.altKey || event.metaKey || event.ctrlKey) return;
        event.preventDefault();
        showPanelWidth(inRem(width()) + way * (event.shiftKey ? LEAP : STEP));
        keep();
      }}
    />
  );
}
