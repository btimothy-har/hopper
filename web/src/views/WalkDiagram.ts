// A trial, never merged. Draws Mermaid, and finds the boxes and arrows in the drawing that a note can be on.
import type { Spot } from "../walkthrough";

export interface Drawing {
  svg: SVGSVGElement;
  spots: Spot[];
}

let count = 0;

/** All that a drawing needs. Links, pictures and scripts are not among it, whatever the words of an agent ask for. */
const DRAWN = new Set(
  "svg g path rect circle ellipse line polygon polyline text tspan title desc defs marker clipPath".split(
    " ",
  ),
);

function clean(part: Element) {
  for (const child of [...part.children]) {
    if (DRAWN.has(child.localName)) clean(child);
    // What was in a link stays, and the link goes.
    else if (child.localName === "a") {
      clean(child);
      child.replaceWith(...child.childNodes);
    } else child.remove();
  }
  for (const { name, value } of [...part.attributes]) {
    if (/^on|href$/i.test(name) || /url\(\s*["']?(?!#)/i.test(value)) part.removeAttribute(name);
  }
}

const tidy = (text: string) => text.replace(/\s+/g, " ").trim();

/** More than this nobody reads, and drawing it holds up the page. */
const MOST_LINES = 200;
const LONGEST = 10_000;

async function drawNow(text: string): Promise<Drawing> {
  if (text.length > LONGEST || text.split("\n").length > MOST_LINES)
    throw new Error("Too long to draw.");
  const { default: mermaid } = await import("mermaid");
  // Its colours are in the style file, so that they follow the day and the night.
  mermaid.initialize({
    theme: "base",
    securityLevel: "stricter",
    sequence: { mirrorActors: false, width: 110, actorMargin: 40, diagramMarginX: 12 },
  });
  count += 1;
  const { svg: source } = await mermaid.render(`walk-diagram-${count}`, text);
  const page = new DOMParser().parseFromString(source, "image/svg+xml");
  const root = page.documentElement;
  if (root.localName !== "svg") throw new Error("The drawing could not be read.");
  clean(root);
  const svg = document.importNode(root, true) as unknown as SVGSVGElement;
  const spots: Spot[] = [];
  for (const part of svg.querySelectorAll("[data-ast], .edgeLabel, .cluster")) {
    // A box may have rows in it that are places of their own.
    const mine = [...part.querySelectorAll("text")].filter(
      (one) => one.closest("[data-ast], .edgeLabel, .cluster") === part,
    );
    const label = tidy(
      mine
        .map((one) => {
          const rows = [...one.querySelectorAll("tspan")];
          return rows.length > 0 ? rows.map((row) => row.textContent).join(" ") : one.textContent;
        })
        .join(" "),
    );
    if (!label) continue;
    const key = `d${spots.length + 1}`;
    part.setAttribute("data-key", key);
    // `n:load` is the box that the agent called `load`.
    const id = part.getAttribute("data-ast")?.replace(/^\w+:/, "");
    spots.push({ key, text: label, ...(id && !/^\d+$/.test(id) ? { more: id } : {}) });
  }
  return { svg, spots };
}

/** Draws it. What goes from left to right goes down, where it would not fit. */
export async function draw(text: string, width: number): Promise<Drawing> {
  const first = await drawNow(text);
  const wide = first.svg.viewBox.baseVal.width;
  const across = /^(\s*(?:flowchart|graph)\s+)(LR|RL)\b/m;
  if (wide <= width * 1.15 || !across.test(text)) return first;
  return drawNow(text.replace(across, "$1TD"));
}
