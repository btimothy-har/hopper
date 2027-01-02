import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "preact/hooks";
import { type Drawing, drawDiagram } from "../../walkthrough/diagram";
import { linesOf, type Place, putLetters } from "../../walkthrough/places";
import { readTable, rowsOf } from "../../walkthrough/table";
import type { Picture, Thing, Version } from "../../walkthrough/things";
import { ChartThing } from "./ChartThing";
import { CodeFile, type RepositoryFile } from "./CodeFile";
import { DiagramThing } from "./DiagramThing";
import { LinkThing } from "./LinkThing";
import { useLettering, usePointed } from "./letters";
import { OwnPage } from "./OwnPage";
import { PicturesThing } from "./PicturesThing";
import { TableThing } from "./TableThing";
import { TextThing } from "./TextThing";

/** Where the content of things is that does not stand in the walkthrough itself. */
export interface Source {
  addressOf: (file: string) => string;
  /** A file of the repository, or nothing when it was not there. */
  code: (path: string) => RepositoryFile | undefined;
}

export function ThingView({ thing, at, source }: { thing: Thing; at: number; source: Source }) {
  if (thing.kind !== "code") return <Shown thing={thing} at={at} source={source} />;
  const [version] = thing.versions;
  const path = version?.file ?? "";
  const file = source.code(path);
  if (file) {
    return (
      <CodeFile
        file={file}
        name={thing.name}
        asked={thing.lines}
        points={version?.points ?? {}}
        thing={at}
      />
    );
  }
  return <MissingCode thing={thing} path={path} at={at} source={source} />;
}

function MissingCode({
  thing,
  path,
  ...rest
}: {
  thing: Thing;
  path: string;
  at: number;
  source: Source;
}) {
  // The same one each time, or drawing it would read it anew.
  const instead = useMemo((): Thing => {
    const text = `${path || "The file"} is not there.`;
    const [version] = thing.versions;
    return {
      ...thing,
      kind: "text",
      versions: [{ name: "", text: version?.text ?? text, points: version?.points ?? {} }],
    };
  }, [thing, path]);
  return <Shown thing={instead} {...rest} />;
}

const picturesOf = ({ steps, file = "" }: Version): Picture[] => steps ?? [{ file, text: "" }];

/** The texts of all versions, of which some are in files. Nothing until all are here. */
function useTexts({ kind, versions }: Thing, addressOf: Source["addressOf"]): string[] | null {
  const [texts, setTexts] = useState<string[] | null>(null);
  useEffect(() => {
    let isGone = false;
    const read = async ({ text, file }: Version): Promise<string> => {
      if (text !== undefined || !file || kind === "pictures") return text ?? "";
      const answer = await fetch(addressOf(file)).catch(() => null);
      return answer?.ok ? answer.text() : `${file} could not be read.`;
    };
    Promise.all(versions.map(read)).then((read) => !isGone && setTexts(read));
    return () => {
      isGone = true;
    };
  }, [kind, versions, addressOf]);
  return texts;
}

/** The drawings of a diagram's versions. Nothing until all are here, and nothing for one that cannot be drawn. */
function useDrawings({ kind }: Thing, texts: string[] | null, width: number) {
  const [drawings, setDrawings] = useState<(Drawing | null)[] | null>(null);
  const draws = kind === "diagram" && width > 0;
  // A drawing that turned around under the person's hand would be worse than one that is pushed along.
  const first = useRef(0);
  if (draws && first.current === 0) first.current = width;
  useEffect(() => {
    if (!draws || !texts) return;
    let isGone = false;
    Promise.all(texts.map((text) => drawDiagram(text, first.current))).then(
      (drawn) => !isGone && setDrawings(drawn),
    );
    return () => {
      isGone = true;
    };
  }, [draws, texts]);
  return drawings;
}

function useWidth() {
  const frame = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(0);
  useLayoutEffect(() => {
    const element = frame.current;
    if (!element) return;
    setWidth(element.clientWidth);
    // In a frame of its own, since what is drawn then may change the size again.
    const observer = new ResizeObserver(() =>
      requestAnimationFrame(() => setWidth(element.clientWidth)),
    );
    observer.observe(element);
    return () => observer.disconnect();
  }, []);
  return { frame, width };
}

function placesOf({ kind }: Thing, version: Version, text: string, drawing?: Drawing | null) {
  switch (kind) {
    case "table":
    case "chart":
      return rowsOf(readTable(text));
    case "pictures":
      return picturesOf(version).map(
        ({ text }, index): Place => ({ key: `s${index + 1}`, number: index + 1, text }),
      );
    case "diagram":
      return drawing ? drawing.places : linesOf(text);
    case "link":
      return [];
    default:
      return linesOf(text);
  }
}

/** What is now is what the person came for. Of other versions the first one is. */
const startsAt = (versions: Version[]) =>
  versions.length > 1 && /^(before|old)\b/i.test(versions[0]?.name ?? "") ? 1 : 0;

/** Everything but code: what it is called, the switch between its versions, and the one that is chosen. */
function Shown({ thing, at, source }: { thing: Thing; at: number; source: Source }) {
  const { kind, versions } = thing;
  const { tell } = useLettering();
  const texts = useTexts(thing, source.addressOf);
  const { frame, width } = useWidth();
  const drawings = useDrawings(thing, texts, width);
  const [chosen, setChosen] = useState(() => startsAt(versions));
  /** What the parts of an agent's own pages are called, which only the pages know. */
  const [told, setTold] = useState<Record<number, Place[]>>({});

  const isReady = texts !== null && (kind !== "diagram" || drawings !== null);
  const drawn = useMemo(() => {
    if (!isReady) return null;
    return versions.map((version, index) => {
      const places =
        kind === "page"
          ? (told[index] ?? [])
          : placesOf(thing, version, texts[index] ?? "", drawings?.[index]);
      return { places, ...putLetters(places, version.points) };
    });
  }, [isReady, texts, drawings, told, thing, kind, versions]);

  useEffect(() => {
    if (!drawn) return;
    const standing = new Map<string, string>();
    for (const { places, marks } of drawn) {
      for (const { key, text } of places) {
        for (const letter of marks.get(key) ?? []) {
          if (!standing.has(letter)) standing.set(letter, text.trim());
        }
      }
    }
    tell(at, standing);
  }, [drawn, at, tell]);

  const root = usePointed(
    at,
    (letter) => versions.some(({ points }) => letter in points),
    (letter) => {
      if (drawn?.[chosen]?.found.has(letter)) return;
      const other = drawn?.findLastIndex(({ found }) => found.has(letter)) ?? -1;
      if (other >= 0) setChosen(other);
    },
  );

  const called = [thing.name || kind, versions[chosen]?.name].filter(Boolean).join(", ");
  const draw = () => {
    const version = versions[chosen];
    const now = drawn?.[chosen];
    if (!texts || !version || !now) return null;
    const text = texts[chosen] ?? "";
    const { places, marks } = now;
    const other = texts[chosen === 0 ? 1 : chosen - 1];
    const drawing = drawings?.[chosen];
    switch (kind) {
      case "table":
        return <TableThing table={readTable(text)} {...{ places, marks, other }} />;
      case "chart":
        return (
          <ChartThing
            table={readTable(text)}
            versions={texts}
            draw={thing.draw}
            {...{ places, marks, width }}
          />
        );
      case "pictures":
        return (
          <PicturesThing
            pictures={picturesOf(version)}
            addressOf={source.addressOf}
            {...{ places, marks }}
          />
        );
      case "link":
        return <LinkThing url={version.url ?? ""} />;
      case "page":
        return versions.map(({ name, points }, index) => (
          <OwnPage
            key={index}
            name={[thing.name, name].filter(Boolean).join(", ")}
            html={texts[index] ?? ""}
            points={points}
            hidden={index !== chosen}
            onPlaces={(places) => setTold((all) => ({ ...all, [index]: places }))}
          />
        ));
      case "diagram":
        if (drawing) return <DiagramThing drawing={drawing} marks={marks} />;
    }
    return <TextThing key={chosen} {...{ places, marks, other }} />;
  };

  return (
    <section class="thing" aria-label={called} ref={root}>
      <header>
        <div class="thing-name">
          {thing.name && <strong>{thing.name}</strong>}
          {thing.from && <span class="quiet">{thing.from}</span>}
        </div>
        {versions.length > 1 && (
          <div class="tabs">
            {versions.map(({ name }, index) => (
              <button
                key={index}
                type="button"
                aria-pressed={index === chosen}
                onClick={() => setChosen(index)}
              >
                {name || `Version ${index + 1}`}
              </button>
            ))}
          </div>
        )}
      </header>
      <div ref={frame}>{draw()}</div>
    </section>
  );
}
