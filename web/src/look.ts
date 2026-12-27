// How large the app is in this browser. A phone and a desktop want different values, so the server does
// not keep it. The values each step stands for are in `styles/look.css`.

export const LOOKS = {
  text: {
    label: "Text size",
    unset: "normal",
    steps: { small: "Small", normal: "Normal", large: "Large", larger: "Larger" },
  },
  spacing: {
    label: "Spacing",
    unset: "normal",
    steps: { tight: "Tight", normal: "Normal", roomy: "Roomy" },
  },
} as const;

export type LookName = keyof typeof LOOKS;

const storageKey = (name: LookName) => `hopper:${name}`;

/** The step this browser chose, or the one for a browser that chose nothing. */
export function chosenLook(name: LookName): string {
  try {
    const held = localStorage.getItem(storageKey(name));
    return held !== null && held in LOOKS[name].steps ? held : LOOKS[name].unset;
  } catch {
    return LOOKS[name].unset;
  }
}

/** Counts at once. A browser that refuses storage keeps it until the page is gone. */
export function chooseLook(name: LookName, step: string): void {
  document.documentElement.dataset[name] = step;
  try {
    localStorage.setItem(storageKey(name), step);
  } catch {
    // It stays as it is on this page.
  }
}

const PANEL_WIDTH = "hopper:panel-width";

/** The width of the panels on the right in rem, or null where this browser chose none. */
function chosenPanelWidth(): number | null {
  try {
    const held = Number(localStorage.getItem(PANEL_WIDTH));
    return Number.isFinite(held) && held > 0 ? held : null;
  } catch {
    return null;
  }
}

/** Shows a width without keeping it, as while the edge is dragged. Null is the usual width of each panel. */
export function showPanelWidth(rem: number | null): void {
  const root = document.documentElement;
  if (rem === null) {
    delete root.dataset.panelWidth;
    root.style.removeProperty("--panel-width");
  } else {
    root.dataset.panelWidth = "chosen";
    root.style.setProperty("--panel-width", `${Math.max(0, rem)}rem`);
  }
}

/** Counts at once, as the looks do. */
export function choosePanelWidth(rem: number | null): void {
  showPanelWidth(rem);
  try {
    if (rem === null) localStorage.removeItem(PANEL_WIDTH);
    else localStorage.setItem(PANEL_WIDTH, `${Math.round(rem * 100) / 100}`);
  } catch {
    // It stays as it is on this page.
  }
}

export function applyLook(): void {
  for (const name of Object.keys(LOOKS) as LookName[]) {
    document.documentElement.dataset[name] = chosenLook(name);
  }
  showPanelWidth(chosenPanelWidth());
}
