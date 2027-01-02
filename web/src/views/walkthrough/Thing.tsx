import { useMemo } from "preact/hooks";
import { queries, useQueries } from "../../data";
import { linesOf, type Place } from "../../walkthrough/places";
import { readTable, rowsOf } from "../../walkthrough/table";
import type { Source, Thing } from "../../wire";
import { ChartThing } from "./ChartThing";
import { CodeThing } from "./CodeThing";
import { DiagramThing } from "./DiagramThing";
import { LinkThing } from "./LinkThing";
import { OwnPageThing } from "./OwnPage";
import { PicturesThing } from "./PicturesThing";
import { type Of, Shown } from "./Shown";
import { useFrom } from "./source";
import { TableThing } from "./TableThing";
import { TextThing } from "./TextThing";

/** Draws a thing. `id` tells it from the others in the stop. */
export function ThingView({ id, thing }: { id: string; thing: Thing }) {
  switch (thing.kind) {
    case "code":
      return (
        <>
          {thing.versions.map((version, index) => (
            <CodeThing key={index} id={`${id}/${index}`} name={thing.name} version={version} />
          ))}
        </>
      );
    case "pictures":
      return <PicturesView id={id} thing={thing} />;
    case "link":
      return <LinkView id={id} thing={thing} />;
    default:
      return <Written id={id} thing={thing} />;
  }
}

function PicturesView({ id, thing }: { id: string; thing: Of<"pictures"> }) {
  const places = useMemo(
    () =>
      thing.versions.map(({ steps }) =>
        steps.map(({ text }, index): Place => ({ key: `s${index + 1}`, number: index + 1, text })),
      ),
    [thing],
  );
  return (
    <Shown id={id} thing={thing} places={places}>
      {({ at, ...drawn }) => (
        <PicturesThing key={at} pictures={thing.versions[at]?.steps ?? []} {...drawn} />
      )}
    </Shown>
  );
}

function LinkView({ id, thing }: { id: string; thing: Of<"link"> }) {
  const places = useMemo(() => thing.versions.map(() => []), [thing]);
  return (
    <Shown id={id} thing={thing} places={places}>
      {({ at }) => <LinkThing url={thing.versions[at]?.url ?? ""} />}
    </Shown>
  );
}

type Written = Of<"text" | "table" | "chart" | "diagram" | "page">;

/** The texts of all versions, of which some are in files. Nothing until all are here. */
function useTexts(versions: Source[]): string[] | null {
  const { worksite, number } = useFrom();
  const names = versions.flatMap(({ file }) => file ?? []);
  const held = useQueries(names.map((name) => queries.walkthroughFile(worksite, number, name)));
  const texts = versions.map(({ text, file = "" }) => {
    if (text !== undefined) return text;
    const { data, error } = held[names.indexOf(file)] ?? {};
    return data ?? (error ? `${file} could not be read. ${error.message}` : null);
  });
  const isReady = texts.every((text) => text !== null);
  // The same list for as long as nothing in it is another, since much is worked out from it.
  // biome-ignore lint/correctness/useExhaustiveDependencies: the texts themselves are what it hangs on
  return useMemo(() => (isReady ? (texts as string[]) : null), [isReady, ...texts]);
}

/** Something that is made from a text. */
function Written({ id, thing }: { id: string; thing: Written }) {
  const texts = useTexts(thing.versions);
  if (!texts) return <p class="loading">Loading…</p>;
  switch (thing.kind) {
    case "page":
      return <OwnPageThing id={id} thing={thing} texts={texts} />;
    case "diagram":
      return <DiagramThing id={id} thing={thing} texts={texts} />;
    case "text":
      return <TextView id={id} thing={thing} texts={texts} />;
    default:
      return <TableView id={id} thing={thing} texts={texts} />;
  }
}

/** The version that one is compared with: the one before it, or for the first the one after. */
const otherThan = (texts: string[], at: number) => texts[at === 0 ? 1 : at - 1];

/** Also what a diagram is that cannot be drawn. */
export function TextView({ id, thing, texts }: { id: string; thing: Thing; texts: string[] }) {
  const places = useMemo(() => texts.map(linesOf), [texts]);
  return (
    <Shown id={id} thing={thing} places={places}>
      {({ at, ...drawn }) => <TextThing key={at} other={otherThan(texts, at)} {...drawn} />}
    </Shown>
  );
}

function TableView({
  id,
  thing,
  texts,
}: {
  id: string;
  thing: Of<"table" | "chart">;
  texts: string[];
}) {
  const tables = useMemo(() => texts.map(readTable), [texts]);
  const places = useMemo(() => tables.map(rowsOf), [tables]);
  return (
    <Shown id={id} thing={thing} places={places}>
      {({ at, ...drawn }) => {
        const table = tables[at] ?? { head: [], rows: [] };
        return thing.kind === "chart" ? (
          <ChartThing table={table} tables={tables} draw={thing.draw} {...drawn} />
        ) : (
          <TableThing table={table} other={tables[at === 0 ? 1 : at - 1]} {...drawn} />
        );
      }}
    </Shown>
  );
}
