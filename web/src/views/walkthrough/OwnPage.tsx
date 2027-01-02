import { useEffect, useMemo, useRef, useState } from "preact/hooks";
import { findPlace, type Place } from "../../walkthrough/places";
import { useLettering } from "./letters";
import { useChoosing } from "./Places";
import { type Of, Shown } from "./Shown";

/** An empty page that the server sends with a policy of its own: `web/public/closed-page.html`. */
const CLOSED_PAGE = "/closed-page.html";
/** A page that is taller scrolls by itself. */
const MOST_HEIGHT = 2400;
const MOST_PLACES = 200;
const LONGEST_PLACE = 120;

/** The colours that a page may use by these names. */
const COLOURS = "surface raised hover selected border control text muted accent on-accent".split(
  " ",
);

/** What stands before an agent's page, so that it looks at home: the app's colours, its text and its controls. */
function startOf(): string {
  const look = getComputedStyle(document.documentElement);
  const colours = COLOURS.map((name) => `--${name}:${look.getPropertyValue(`--${name}`)}`);
  const { fontSize } = getComputedStyle(document.body);
  return `<!doctype html><meta charset="utf-8"><style>
:root { color-scheme: light dark; ${colours.join(";")};
  --good: light-dark(#1f6b35, #86d79b); --bad: light-dark(#a3243b, #ff9aa8); }
* { box-sizing: border-box; }
html { position: relative; }
body { margin: 0; padding: 1em; background: var(--surface); color: var(--text);
  font: ${fontSize}/1.45 system-ui, sans-serif; overflow-wrap: anywhere; }
button { min-height: 2.75em; padding: 0 .9em; border: 1px solid var(--control); border-radius: .5em;
  background: var(--surface); color: inherit; font: inherit; font-weight: 600; cursor: pointer; }
button:hover { background: var(--hover); }
button:disabled { color: var(--muted); cursor: default; }
button[aria-pressed="true"] { background: var(--selected); }
input, select { accent-color: var(--accent); font: inherit; max-width: 100%; }
.hopper-letter { position: absolute; z-index: 9; display: grid; place-items: center; width: 1.6em; height: 1.6em;
  border-radius: 50%; background: #f4b860; color: #2b1d00; font: 700 .8em/1 system-ui; pointer-events: none; }
.hopper-letter[hidden] { display: none; }
.hopper-chosen { outline: 2px solid var(--accent); outline-offset: 2px; }
</style>`;
}

/** What comes out of the page. An agent wrote it, so nothing in it is taken as it is. */
function readMessage(data: unknown): { height?: number; places?: Place[]; chosen?: string } {
  const { height, places, chosen } = (data ?? {}) as Record<string, unknown>;
  return {
    ...(typeof chosen === "string" && { chosen }),
    ...(typeof height === "number" && height > 0 && { height: Math.min(height, MOST_HEIGHT) }),
    ...(Array.isArray(places) && {
      places: places
        .filter((one): one is string => typeof one === "string")
        .slice(0, MOST_PLACES)
        .map((one) => ({ key: one, text: one.slice(0, LONGEST_PLACE) })),
    }),
  };
}

/**
 * A page that an agent made itself. It runs in a frame with an origin of its own and a policy that loads nothing, so it
 * reaches neither the app, nor the sign-in, nor the network. Three things come out: its height, what its parts are
 * called, and which one the person pressed.
 */
function OwnPage({
  name,
  html,
  points,
  hidden,
  onPlaces,
}: {
  name: string;
  html: string;
  points: Record<string, string>;
  /** Another version is shown. The page stays as the person left it. */
  hidden: boolean;
  onPlaces: (places: Place[]) => void;
}) {
  const frame = useRef<HTMLIFrameElement>(null);
  const port = useRef<MessagePort | null>(null);
  const [height, setHeight] = useState(0);
  const { pointed } = useLettering();
  const choosing = useChoosing();
  const choose = useRef(choosing.choose);
  choose.current = choosing.choose;
  const [parts, setParts] = useState<Place[]>([]);
  const chosen = hidden ? undefined : parts.find(({ key }) => choosing.lookOf(key) === "chosen");
  useEffect(() => port.current?.postMessage({ chosen: chosen?.key ?? null }), [chosen]);

  const open = () => {
    const window = frame.current?.contentWindow;
    // It loads again when the page leaves for another address, and nothing is handed to what is there then.
    if (!window || port.current) return;
    const { port1, port2 } = new MessageChannel();
    port.current = port1;
    port1.onmessage = ({ data }) => {
      const told = readMessage(data);
      if (told.height) setHeight(told.height);
      if (told.chosen !== undefined) choose.current(told.chosen);
      if (!told.places) return;
      setParts(told.places);
      onPlaces(told.places);
      const letters = Object.entries(points).flatMap(([letter, words]) => {
        const place = findPlace(told.places ?? [], words).places[0];
        return place ? [[letter, place.key]] : [];
      });
      port1.postMessage({ letters: Object.fromEntries(letters) });
    };
    // Its origin is its own, which no name stands for.
    window.postMessage({ start: startOf(), html }, "*", [port2]);
  };
  useEffect(() => () => port.current?.close(), []);

  useEffect(() => {
    if (!pointed || hidden || !(pointed.letter in points)) return;
    port.current?.postMessage({ show: pointed.letter });
    frame.current?.focus({ preventScroll: true });
    frame.current?.scrollIntoView({ block: "nearest", behavior: "smooth" });
  }, [pointed, hidden, points]);

  return (
    <iframe
      ref={frame}
      class="own-page"
      title={name}
      sandbox="allow-scripts"
      src={CLOSED_PAGE}
      hidden={hidden}
      style={{ height: `${height}px` }}
      onLoad={open}
    />
  );
}

/** All versions stay there behind the switch, so that each is as the person left it. */
export function OwnPageThing({
  id,
  thing,
  texts,
}: {
  id: string;
  thing: Of<"page">;
  texts: string[];
}) {
  /** What the parts are called, which only the pages know. */
  const [told, setTold] = useState<Record<number, Place[]>>({});
  const places = useMemo(() => texts.map((_, index) => told[index] ?? []), [texts, told]);
  return (
    <Shown id={id} thing={thing} places={places}>
      {({ at }) =>
        thing.versions.map(({ name, points }, index) => (
          <OwnPage
            key={index}
            name={[thing.name, name].filter(Boolean).join(", ")}
            html={texts[index] ?? ""}
            points={points}
            hidden={index !== at}
            onPlaces={(places) => setTold((all) => ({ ...all, [index]: places }))}
          />
        ))
      }
    </Shown>
  );
}
