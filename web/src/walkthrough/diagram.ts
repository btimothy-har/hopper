import type { Place } from "./places";

export interface Drawing {
  svg: SVGSVGElement;
  /** The boxes and arrows that have words. Each has its key in `data-key`. */
  places: Place[];
}

/** All that a drawing needs. Links, pictures, styles and scripts are not among it, whatever an agent's words ask for. */
const DRAWN = new Set([
  ..."svg g path rect circle ellipse line polygon polyline text tspan".split(" "),
  ..."title desc defs marker clipPath".split(" "),
]);
const LOADS = /url\(\s*["']?(?!#)/i;

/** What Mermaid marks as a part of the diagram, and its own group for the words of an arrow. */
const PARTS = "[data-ast], .edgeLabel, .cluster";

/** More than this nobody reads, and drawing it holds up the page. */
const MOST_LINES = 200;
const LONGEST = 10_000;

let drawn = 0;

function clean(part: Element): void {
  for (const child of [...part.children]) {
    if (DRAWN.has(child.localName)) clean(child);
    else if (child.localName === "a") {
      // What was in a link stays, and the link goes.
      clean(child);
      child.replaceWith(...child.childNodes);
    } else child.remove();
  }
  for (const { name, value } of [...part.attributes]) {
    if (/^on|href$/i.test(name) || LOADS.test(value)) part.removeAttribute(name);
  }
}

/** The app's policy lets no style be written into the page, and Mermaid's colours are in some. A script may set them. */
function takeStyles(svg: SVGSVGElement): void {
  for (const part of [svg, ...svg.querySelectorAll<SVGElement>("[style]")]) {
    const style = part.getAttribute("style") ?? "";
    part.removeAttribute("style");
    part.style.cssText = style;
  }
}

const wordsOf = (text: Element) => {
  const rows = [...text.querySelectorAll("tspan")];
  return rows.length > 0 ? rows.map((row) => row.textContent).join(" ") : text.textContent;
};

/** Gives every part with words in it a key. */
function findPlaces(svg: SVGSVGElement): Place[] {
  const places: Place[] = [];
  for (const part of svg.querySelectorAll(PARTS)) {
    // A box may have others in it, which are places of their own.
    const own = [...part.querySelectorAll("text")].filter((one) => one.closest(PARTS) === part);
    const text = own.map(wordsOf).join(" ").replace(/\s+/g, " ").trim();
    if (!text) continue;
    const key = `d${places.length + 1}`;
    part.setAttribute("data-key", key);
    // `n:load` is the box that the agent called `load`.
    const name = /^\w+:(.*\D.*)$/.exec(part.getAttribute("data-ast") ?? "")?.[1];
    places.push({ key, text, ...(name ? { more: name } : {}) });
  }
  return places;
}

async function drawNow(text: string): Promise<Drawing> {
  const { default: mermaid } = await import("mermaid");
  mermaid.initialize({
    // Its colours are in `walkthrough.css`, so that they follow the day and the night.
    theme: "base",
    securityLevel: "stricter",
    sequence: { mirrorActors: false, width: 110, actorMargin: 40, diagramMarginX: 12 },
  });
  drawn += 1;
  const { svg: source } = await mermaid.render(`diagram-${drawn}`, text);
  const root = new DOMParser().parseFromString(source, "image/svg+xml").documentElement;
  if (root.localName !== "svg") throw new Error("The drawing could not be read.");
  clean(root);
  const svg = document.importNode(root, true) as unknown as SVGSVGElement;
  takeStyles(svg);
  return { svg, places: findPlaces(svg) };
}

/** Draws Mermaid, or nothing where it cannot be drawn. What goes across goes down where it would not fit. */
export async function drawDiagram(text: string, width: number): Promise<Drawing | null> {
  if (text.length > LONGEST || text.split("\n").length > MOST_LINES) return null;
  try {
    const drawing = await drawNow(text);
    const across = /^(\s*(?:flowchart|graph)\s+)(?:LR|RL)\b/m;
    if (drawing.svg.viewBox.baseVal.width <= width * 1.15 || !across.test(text)) return drawing;
    return await drawNow(text.replace(across, "$1TD"));
  } catch {
    return null;
  }
}
