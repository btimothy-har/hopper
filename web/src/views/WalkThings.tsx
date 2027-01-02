// A trial, never merged. Draws what a stop shows. Every kind has places, and letters and notes find them alike.
import type { ComponentChildren } from "preact";
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "preact/hooks";
import { FoldIcon } from "../ui/icons";
import {
  type CodeLine,
  type Content,
  codePlace,
  codeSpots,
  type FileChange,
  fileName,
  fileOf,
  find,
  hunks,
  numberIn,
  type Place,
  part,
  readTable,
  rowSpots,
  type Spot,
  type Thing,
  textSpots,
  useTexts,
} from "../walkthrough";
import { type Drawing, draw } from "./WalkDiagram";
import { NotesAt } from "./WalkNotes";
import { type Found, many, toStop, useChoosing, useWalking } from "./walking";

/** The letters that stand at each place, by its key. */
type Marks = Record<string, string[]>;

function mark(spots: Spot[], points: Record<string, string>): { marks: Marks; found: Found } {
  const marks: Marks = {};
  const found: Found = {};
  for (const [letter, wanted] of Object.entries(points)) {
    const fit = find(spots, wanted);
    found[letter] = fit.times;
    for (const { key } of fit.spots) marks[key] = [...(marks[key] ?? []), letter];
  }
  return { marks, found };
}

const Letters = ({ of }: { of: string[] | undefined }) =>
  of ? (
    <span class="walk-letters">
      {of.map((letter) => (
        <span key={letter} class="walk-mark">
          {letter}
        </span>
      ))}
    </span>
  ) : null;

/** Goes to a letter that was pressed, and lets it light up. */
function usePointed(has: (letter: string) => boolean, ready: (letter: string) => void) {
  const { pointed } = useWalking();
  const root = useRef<HTMLElement>(null);
  // biome-ignore lint/correctness/useExhaustiveDependencies: once for each press
  useEffect(() => {
    if (!pointed || !has(pointed.letter)) return;
    ready(pointed.letter);
    // Once another version or a folded file is on the page.
    const timer = setTimeout(() => {
      const all = root.current?.querySelectorAll(`[data-marks~="${pointed.letter}"]`) ?? [];
      // The same letter may be in two things. Both light up, and the first one is gone to.
      const first = document.querySelector(`.walk-thing [data-marks~="${pointed.letter}"]`);
      const target = first ?? root.current;
      if (target && root.current?.contains(target)) {
        target.scrollIntoView({ block: "center", behavior: "smooth" });
      }
      for (const one of all) {
        one.classList.remove("flash");
        // Reading it makes the browser start the same animation anew.
        one.getBoundingClientRect();
        one.classList.add("flash");
      }
    }, 80);
    return () => clearTimeout(timer);
  }, [pointed]);
  return root;
}

/** Choosing text to copy ends in a click too. */
const selecting = () => getSelection()?.isCollapsed === false;

export function ThingView({ thing, stop, index }: { thing: Thing; stop: number; index: number }) {
  if (thing.kind === "code") return <CodeThing thing={thing} stop={stop} index={index} />;
  return <Shown thing={thing} stop={stop} index={index} />;
}

const LOOKS = { "+": "added", "-": "removed", " ": "same" } as const;

/** What one version looks like to those that draw it. */
interface Body {
  text: string;
  content: Content;
  spots: Spot[];
  marks: Marks;
  on: string;
  place: (keys: string[]) => Place;
}

function useDrawings(thing: Thing, texts: string[] | null, now: number) {
  // Only the first width counts. A drawing that turned around under the person's hand would be worse.
  const [width, setWidth] = useState(0);
  if (width === 0 && now > 0) setWidth(now);
  const [drawings, setDrawings] = useState<(Drawing | null)[] | null>(null);
  useEffect(() => {
    if (thing.kind !== "diagram" || !texts || width === 0) return;
    let gone = false;
    const all = texts.map((text) => draw(text, width).catch(() => null));
    Promise.all(all).then((got) => !gone && setDrawings(got));
    return () => {
      gone = true;
    };
  }, [thing, texts, width]);
  return drawings;
}

/** The labels that an agent gave the parts of its page. */
function labelsIn(html: string): Spot[] {
  const page = new DOMParser().parseFromString(html, "text/html");
  const named = [...page.querySelectorAll("[data-place]")].map(
    (one) => one.getAttribute("data-place") ?? "",
  );
  // Parts that a script makes have their label in the script.
  const made = [
    ...html.matchAll(/data-place=\\?["']([^"'$\\]+)|dataset\.place\s*=\s*["']([^"']+)/g),
  ];
  const all = new Set([...named, ...made.map((one) => one[1] ?? one[2] ?? "")].filter(Boolean));
  return [...all].map((label) => ({ key: label, text: label }));
}

function spotsOf(thing: Thing, text: string, content: Content, drawing?: Drawing | null): Spot[] {
  switch (thing.kind) {
    case "table":
    case "chart":
      return rowSpots(readTable(text).rows);
    case "pictures":
      return (content.steps ?? [{ file: content.file ?? "", text: "" }]).map((step, index) => ({
        key: `s${index + 1}`,
        number: index + 1,
        text: step.text,
      }));
    case "diagram":
      return drawing ? drawing.spots : textSpots(text);
    case "page":
      return labelsIn(text);
    case "link":
      return [];
    default:
      return textSpots(text);
  }
}

const COUNTED = { table: "row", chart: "row", pictures: "step" } as Record<string, string>;

function spotWords(kind: Thing["kind"], chosen: Spot[]): string {
  const [first] = chosen;
  const last = chosen.at(-1);
  if (!first || !last) return "";
  if (first.number === undefined) return `“${first.text}”`;
  const what = COUNTED[kind] ?? "line";
  if (first !== last) return `${what}s ${first.number}-${last.number}`;
  return what === "line" || !first.text
    ? `${what} ${first.number}`
    : `${what} ${first.number} “${first.text}”`;
}

function Shown({ thing, stop, index }: { thing: Thing; stop: number; index: number }) {
  const { walk, kept, write, tell, focus } = useWalking();
  const { kind, versions } = thing;
  const id = `${stop}/${index}`;
  const texts = useTexts(walk, thing);
  const frame = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(0);
  const drawings = useDrawings(thing, texts, width);
  const [at, setAt] = useState(() => {
    const note = kept.notes.find((one) => `note-${one.id}` === focus)?.place.on;
    const found = versions.findIndex((_, number) => note === `${id}/${number}`);
    if (found >= 0) return found;
    // What is now is what the person came for. Of others the first one is.
    return /^(before|old)/i.test(versions[0].name) && versions.length > 1 ? 1 : 0;
  });
  useLayoutEffect(() => {
    const element = frame.current;
    if (!element) return;
    // Later, since what is drawn then changes the size again.
    const observer = new ResizeObserver(() =>
      requestAnimationFrame(() => setWidth(element.clientWidth)),
    );
    setWidth(element.clientWidth);
    observer.observe(element);
    return () => observer.disconnect();
  }, []);

  const ready = texts && (kind !== "diagram" || drawings);
  const all = useMemo(
    () =>
      ready
        ? versions.map((content, number) => {
            const spots = spotsOf(thing, texts[number] ?? "", content, drawings?.[number]);
            return { spots, ...mark(spots, content.points) };
          })
        : null,
    [ready, texts, drawings, thing, versions],
  );
  useEffect(() => {
    if (!all) return;
    const found: Found = {};
    for (const one of all) {
      for (const [letter, times] of Object.entries(one.found)) {
        found[letter] = Math.max(found[letter] ?? 0, times);
      }
    }
    tell(id, found);
  }, [all, id, tell]);

  const root = usePointed(
    (letter) => versions.some(({ points }) => letter in points),
    (letter) => {
      if (all?.[at]?.found[letter]) return;
      const other = all?.findLastIndex((one) => one.found[letter]) ?? -1;
      if (other >= 0) setAt(other);
    },
  );

  const content = versions[at] ?? versions[0];
  const now = all?.[at];
  const on = `${id}/${at}`;
  const called = [thing.name || kind, content.name].filter(Boolean).join(", ");
  const place = (keys: string[]): Place => {
    const chosen = (now?.spots ?? []).filter(({ key }) => keys.includes(key));
    const whole = { on, stop, label: called };
    const [first] = chosen;
    const last = chosen.at(-1);
    if (!first || !last) return whole;
    const quote = chosen.map(({ text, more }) => (kind === "table" ? more : text)).join("\n");
    const label = `${called}, ${spotWords(kind, chosen)}`;
    return { ...whole, first: first.key, last: last.key, label, quote };
  };
  const text = texts?.[at] ?? "";
  const body: Body = { text, content, spots: now?.spots ?? [], marks: now?.marks ?? {}, on, place };
  const other = texts?.[at === 0 ? 1 : at - 1];
  // Only lines and rows stand one under the other. Everywhere else the notes come after the thing.
  const inside = kind === "table" || kind === "text" || (kind === "diagram" && !drawings?.[at]);
  const drawBody = () => {
    if (!ready) return null;
    const drawing = drawings?.[at];
    if (kind === "table") return <Table {...body} other={other} />;
    if (kind === "chart") return <Chart {...body} texts={texts} draw={thing.draw} width={width} />;
    if (kind === "pictures") return <Pictures {...body} />;
    if (kind === "diagram" && drawing) return <Diagram {...body} drawing={drawing} />;
    if (kind === "link") return <Link content={content} name={called} />;
    if (kind === "page") {
      return versions.map((one, number) => (
        // All stay there behind the switch, so that each is as the person left it.
        <OwnPage
          key={number}
          name={called}
          html={texts[number] ?? ""}
          points={one.points}
          hidden={number !== at}
          onPlace={(label) => {
            if (body.spots.some(({ key }) => key === label)) write(place([label]));
            else write({ on, stop, first: label, last: label, label: `${called}, “${label}”` });
          }}
        />
      ));
    }
    return <Lines {...body} other={other} />;
  };
  return (
    <section
      class="walk-versions"
      aria-label={called}
      ref={(element) => {
        root.current = element;
      }}
    >
      <header>
        <div class="walk-called">
          {thing.name && <strong>{thing.name}</strong>}
          {thing.from && <span class="quiet">{thing.from}</span>}
        </div>
        {kind === "link" && content.url && (
          <a
            class="button small"
            href={address(walk.id, content.url)}
            target="_blank"
            rel="noopener"
          >
            Open ↗
          </a>
        )}
        {!kept.went && (
          <button
            type="button"
            class="button small"
            aria-label={`Note on ${called}`}
            onClick={() => write(place([]))}
          >
            Note
          </button>
        )}
        {versions.length > 1 && (
          <div class="tabs">
            {versions.map(({ name }, number) => (
              <button
                key={number}
                type="button"
                aria-pressed={number === at}
                onClick={() => setAt(number)}
              >
                {name || `Version ${number + 1}`}
              </button>
            ))}
          </div>
        )}
      </header>
      {inside && <NotesAt on={on} />}
      <div class={`walk-body ${kind}`} ref={frame}>
        {drawBody()}
      </div>
      {!inside && (
        <NotesAt
          on={on}
          all
          others={[
            { key: "", label: "All of it", place: place([]) },
            ...body.spots
              .filter(({ text }) => text)
              .map(({ key, text }) => ({ key, label: text, place: place([key]) })),
          ]}
        />
      )}
    </section>
  );
}

// ---- text

function Lines({ text, spots, marks, on, place, other }: Body & { other: string | undefined }) {
  const keys = spots.map(({ key }) => key);
  const { chosen, noted, choose, stretch } = useChoosing(on, keys, place);
  const others = new Set(other === undefined ? [] : textSpots(other).map((one) => one.text));
  const same = spots.filter((one) => others.has(one.text)).length;
  // Where nearly all differs, marking it says nothing.
  const compare = same > spots.length / 3;
  return (
    <div class="walk-code" key={text}>
      {spots.map(({ key, number, text: line }) => {
        const looks = ["walk-line"];
        if (compare && line.trim() && !others.has(line)) looks.push("differs");
        if (chosen.includes(key)) looks.push("chosen");
        if (noted.includes(key)) looks.push("noted");
        if (marks[key]) looks.push("marked");
        return (
          <div key={key}>
            {/* biome-ignore lint/a11y/noStaticElementInteractions: the button in it does the same */}
            {/* biome-ignore lint/a11y/useKeyWithClickEvents: the button in it does the same */}
            <div
              class={looks.join(" ")}
              data-marks={marks[key]?.join(" ")}
              onClick={() => !selecting() && choose(key)}
            >
              <button type="button" class="walk-line-number" aria-label={`Note on line ${number}`}>
                {number}
              </button>
              <code style={hanging(line)}>{line.replace(/\t/g, TAB) || " "}</code>
              <Letters of={marks[key]} />
            </div>
            <NotesAt on={on} last={key} stretch={stretch} />
          </div>
        );
      })}
    </div>
  );
}

// ---- tables and charts

function Table({ text, marks, on, place, spots, other }: Body & { other: string | undefined }) {
  const { head, rows } = useMemo(() => readTable(text), [text]);
  const before = useMemo(
    () => new Map((other === undefined ? [] : readTable(other).rows).map((row) => [row[0], row])),
    [other],
  );
  const keys = spots.map(({ key }) => key);
  const { chosen, noted, choose, stretch } = useChoosing(on, keys, place);
  const width = Math.max(head.length, ...rows.map((row) => row.length));
  const columns = Array.from({ length: width }, (_, column) => column);
  const numeric = columns.map(
    (column) => column > 0 && rows.every((row) => !row[column] || numberIn(row[column]) !== null),
  );
  const differs = (row: string[], column: number) =>
    before.size > 0 && (before.get(row[0])?.[column] ?? "") !== (row[column] ?? "");
  const changes = rows.filter((row) => columns.some((column) => differs(row, column))).length;
  const compare = changes < rows.length || rows.length < 4;
  return (
    <div class="walk-table">
      <table>
        <thead>
          <tr>
            {columns.map((column) => (
              <th key={column} class={numeric[column] ? "number" : undefined}>
                {head[column]}
              </th>
            ))}
          </tr>
        </thead>
        {rows.map((row, index) => {
          const key = keys[index] ?? "";
          const looks = [];
          if (chosen.includes(key)) looks.push("chosen");
          if (noted.includes(key)) looks.push("noted");
          if (marks[key]) looks.push("marked");
          return (
            <tbody key={key}>
              <tr
                class={looks.join(" ")}
                data-marks={marks[key]?.join(" ")}
                onClick={() => !selecting() && choose(key)}
              >
                {columns.map((column) => {
                  const cell = [];
                  if (numeric[column]) cell.push("number");
                  if (compare && column > 0 && differs(row, column)) cell.push("differs");
                  return (
                    <td key={column} class={cell.join(" ")}>
                      {column === 0 ? (
                        <button type="button" class="walk-row-name">
                          {row[0] || "–"}
                          <Letters of={marks[key]} />
                        </button>
                      ) : (
                        row[column]
                      )}
                    </td>
                  );
                })}
              </tr>
              <tr class="walk-under">
                <td colSpan={width}>
                  <NotesAt on={on} last={key} stretch={stretch} />
                </td>
              </tr>
            </tbody>
          );
        })}
      </table>
    </div>
  );
}

const SERIES = 5;
const TALL = 220;
const ROOM = { top: 24, right: 8, bottom: 26 };

/** Whole steps of 1, 2 or 5 up to the highest value. */
function steps(low: number, high: number): number[] {
  const rough = (high - low || 1) / 4;
  const ten = 10 ** Math.floor(Math.log10(rough));
  const step = ([1, 2, 5, 10].find((one) => one * ten >= rough) ?? 10) * ten;
  const first = Math.floor(low / step) * step;
  const count = Math.ceil((high - first) / step);
  return Array.from({ length: count + 1 }, (_, index) => first + index * step);
}

const short = (value: number) =>
  Math.abs(value) >= 10_000
    ? `${Number((value / 1000).toFixed(1))}k`
    : `${Number(value.toFixed(3))}`;

/** A table that is drawn. Its rows are its places, so that it can be read as one too. */
function Chart(
  props: Body & { texts: string[]; draw: Thing["draw"]; width: number; other?: undefined },
) {
  const { text, texts, draw: look, width, marks, on, place, spots } = props;
  const { writing, write, kept } = useWalking();
  const [numbers, setNumbers] = useState(false);
  const [over, setOver] = useState<number | null>(null);
  const { head, rows } = useMemo(() => readTable(text), [text]);
  const columns = head
    .map((name, column) => ({ name, column }))
    .filter(({ column }) => column > 0 && rows.some((row) => numberIn(row[column]) !== null))
    .slice(0, SERIES);
  // All versions have one scale, or the switch would lie.
  const values = texts
    .flatMap((one) => readTable(one).rows)
    .flatMap((row) => columns.map(({ column }) => numberIn(row[column]) ?? 0));
  if (columns.length === 0 || rows.length === 0) return <Table {...props} other={undefined} />;
  const ticks = steps(Math.min(0, ...values), Math.max(...values, 0));
  const low = ticks[0] ?? 0;
  const high = ticks.at(-1) ?? 1;
  const left = Math.max(...ticks.map((tick) => short(tick).length)) * 7 + 12;
  const across = Math.max(width - left - ROOM.right, 50);
  const each = across / rows.length;
  const down = TALL - ROOM.top - ROOM.bottom;
  const y = (value: number) => ROOM.top + down - ((value - low) / (high - low || 1)) * down;
  const middle = (index: number) => left + each * (index + 0.5);
  const longest = Math.max(...rows.map((row) => (row[0] ?? "").length)) * 6.6 + 10;
  const every = Math.ceil(longest / each);
  const chosen = writing?.on === on ? spots.findIndex(({ key }) => key === writing.first) : -1;
  const shown = over ?? (chosen >= 0 ? chosen : null);
  const thick = Math.min(24, Math.max(1, (each * 0.8) / columns.length - (each > 12 ? 2 : 0)));
  const gap = each > 12 ? 2 : 0;
  const group = columns.length * (thick + gap) - gap;
  return (
    <>
      <div class="walk-legend">
        {shown !== null && <strong>{rows[shown]?.[0]}</strong>}
        {columns.map(({ name, column }, index) => (
          <span key={column}>
            <i class={`series-${index + 1}`} />
            {name} {shown !== null && <b>{rows[shown]?.[column] || "–"}</b>}
          </span>
        ))}
        <button type="button" class="link" onClick={() => setNumbers(!numbers)}>
          {numbers ? "Chart" : "Numbers"}
        </button>
      </div>
      {numbers ? (
        <Table {...props} other={undefined} />
      ) : (
        <svg
          class="walk-chart"
          width={width}
          height={TALL}
          role="img"
          aria-label={`${head.slice(1).join(", ")} for each ${head[0]}`}
          onPointerLeave={() => setOver(null)}
        >
          {ticks.map((tick) => (
            <g key={tick}>
              <path class="grid" d={`M${left} ${y(tick)}H${width - ROOM.right}`} />
              <text class="soft" x={left - 6} y={y(tick) + 4} text-anchor="end">
                {short(tick)}
              </text>
            </g>
          ))}
          {shown !== null && (
            <rect
              class="over"
              x={middle(shown) - each / 2}
              y={ROOM.top}
              width={each}
              height={down}
            />
          )}
          {look === "bars" &&
            rows.map((row, index) =>
              columns.map(({ column }, series) => {
                const value = numberIn(row[column]);
                if (value === null) return null;
                const top = Math.min(y(value), y(0));
                return (
                  <rect
                    key={`${index} ${column}`}
                    class={`series-${series + 1}`}
                    x={middle(index) - group / 2 + series * (thick + gap)}
                    y={top}
                    width={thick}
                    height={Math.abs(y(value) - y(0))}
                    rx={Math.min(3, thick / 3)}
                  />
                );
              }),
            )}
          {look === "lines" &&
            columns.map(({ column }, series) => {
              const dots = rows.flatMap((row, index) => {
                const value = numberIn(row[column]);
                return value === null ? [] : [[middle(index), y(value)] as const];
              });
              return (
                <g key={column}>
                  <path
                    class={`line series-${series + 1}`}
                    d={dots.map((dot, index) => `${index ? "L" : "M"}${dot.join(" ")}`).join("")}
                  />
                  {rows.length <= 16 &&
                    dots.map(([cx, cy]) => (
                      <circle key={cx} class={`series-${series + 1}`} cx={cx} cy={cy} r="4" />
                    ))}
                </g>
              );
            })}
          {rows.map((row, index) => {
            const key = spots[index]?.key ?? "";
            return (
              <g key={key}>
                {index % every === 0 && (
                  <text class="soft" x={middle(index)} y={TALL - 8} text-anchor="middle">
                    {row[0]}
                  </text>
                )}
                {marks[key]?.map((letter, count) => (
                  <g key={letter} data-marks={letter} class="letter">
                    <circle cx={middle(index) + count * 20} cy={12} r="10" />
                    <text x={middle(index) + count * 20} y={16} text-anchor="middle">
                      {letter}
                    </text>
                  </g>
                ))}
                {/* biome-ignore lint/a11y/noStaticElementInteractions: a note has a list of the places */}
                <rect
                  class="hit"
                  x={middle(index) - each / 2}
                  y={0}
                  width={each}
                  height={TALL}
                  onPointerEnter={() => setOver(index)}
                  onClick={() => !kept.went && write(place([key]))}
                />
              </g>
            );
          })}
        </svg>
      )}
    </>
  );
}

// ---- diagrams

function Diagram({ drawing, marks, on, place }: Body & { drawing: Drawing }) {
  const { writing, write, kept } = useWalking();
  const holder = useRef<HTMLDivElement>(null);
  const [spots, setSpots] = useState<{ letter: string; left: number; top: number }[]>([]);
  useLayoutEffect(() => {
    const box = holder.current;
    if (!box) return;
    const { svg } = drawing;
    const { width, height } = svg.viewBox.baseVal;
    svg.setAttribute("width", `${width}`);
    svg.setAttribute("height", `${height}`);
    // Smaller where it does not fit, but never too small to read. Then it is pushed along.
    svg.style.width = `max(${Math.round(width * 0.72)}px, min(100%, ${Math.round(width)}px))`;
    svg.style.maxWidth = "none";
    svg.style.height = "auto";
    box.replaceChildren(svg);
    const put = () => {
      const from = box.getBoundingClientRect();
      setSpots(
        Object.entries(marks).flatMap(([key, letters]) => {
          const part = svg.querySelector(`[data-key="${key}"]`)?.getBoundingClientRect();
          if (!part) return [];
          return letters.map((letter, index) => ({
            letter,
            left: part.right - from.left + index * 20,
            top: part.top - from.top,
          }));
        }),
      );
    };
    put();
    const observer = new ResizeObserver(() => requestAnimationFrame(put));
    observer.observe(svg);
    return () => observer.disconnect();
  }, [drawing, marks]);
  const chosen = writing?.on === on ? writing.first : undefined;
  useLayoutEffect(() => {
    for (const part of drawing.svg.querySelectorAll("[data-key]")) {
      part.classList.toggle("chosen", part.getAttribute("data-key") === chosen);
    }
  }, [drawing, chosen]);
  return (
    <div class="walk-diagram">
      <div class="walk-drawn">
        {/* biome-ignore lint/a11y/noStaticElementInteractions: a note has a list of the places */}
        {/* biome-ignore lint/a11y/useKeyWithClickEvents: a note has a list of the places */}
        <div
          ref={holder}
          onClick={({ target }) => {
            const key = (target as Element).closest("[data-key]")?.getAttribute("data-key");
            if (key && !kept.went) write(place([key]));
          }}
        />
        {spots.map(({ letter, left, top }) => (
          <span
            key={letter}
            class="walk-mark"
            data-marks={letter}
            style={{ left: `${left}px`, top: `${top}px` }}
          >
            {letter}
          </span>
        ))}
      </div>
    </div>
  );
}

// ---- pictures

function Pictures({ content, spots, marks, on, place }: Body) {
  const { walk, writing, write, kept } = useWalking();
  const all = content.steps ?? [{ file: content.file ?? "", text: "" }];
  return (
    <ol class={all.length > 1 ? "walk-strip" : "walk-strip single"}>
      {all.map((step, index) => {
        const key = spots[index]?.key ?? "";
        const chosen = writing?.on === on && writing.first === key;
        return (
          <li key={key} class={chosen ? "chosen" : undefined} data-marks={marks[key]?.join(" ")}>
            <button
              type="button"
              disabled={kept.went}
              aria-label={`Note on ${step.text || "this picture"}`}
              onClick={() => write(place([key]))}
            >
              <img src={`/walk/${walk.id}/files/${step.file}`} alt={step.text} />
              <span>
                {step.text}
                <Letters of={marks[key]} />
              </span>
            </button>
          </li>
        );
      })}
    </ol>
  );
}

// ---- what runs

/** In the trial an address without a host is a page beside the payload, which stands for something that runs. */
const address = (walk: string, url: string) =>
  /^https?:/.test(url) ? url : `/walk/${walk}/live/${url.replace(/^\.?\//, "")}`;

/** Only what runs on this machine is shown in the page. Anything else is a link. */
const near = (url: string) => !/^[a-z]+:/i.test(url) || /^https?:\/\/(127\.|localhost)/.test(url);

function Link({ content: { url = "" }, name }: { content: Content; name: string }) {
  const { walk } = useWalking();
  if (!near(url)) return <p class="walk-far">{url}</p>;
  return (
    <iframe
      class="walk-running"
      title={name}
      sandbox="allow-scripts allow-forms"
      src={address(walk.id, url)}
    />
  );
}

/** The app's colours and controls, so that what an agent makes looks at home. */
function dressed(html: string, points: Record<string, string>, size: string) {
  const look = getComputedStyle(document.documentElement);
  const names = ["surface", "raised", "hover", "selected", "border", "control", "text", "muted"];
  const colours = [...names, "accent", "on-accent"].map(
    (name) => `--${name}:${look.getPropertyValue(`--${name}`)};`,
  );
  // Nothing in it can end the script early.
  const letters = JSON.stringify(points).replace(/</g, "\\u003c");
  return `<!doctype html><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy"
  content="default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; img-src data:">
<style>
:root { color-scheme: light dark; ${colours.join("")}
  --good: light-dark(#1f6b35, #86d79b); --bad: light-dark(#a3243b, #ff9aa8); }
* { box-sizing: border-box; }
html { position: relative; }
body { margin: 0; padding: 1em; background: var(--surface); color: var(--text);
  font: ${size}/1.45 system-ui, sans-serif; overflow-wrap: anywhere; }
button { min-height: 2.75em; padding: 0 .9em; border: 1px solid var(--control); border-radius: .5em;
  background: var(--surface); color: inherit; font: inherit; font-weight: 600; cursor: pointer; }
button:hover { background: var(--hover); }
button:disabled { color: var(--muted); cursor: default; }
button[aria-pressed="true"] { background: var(--selected); }
input, select { accent-color: var(--accent); font: inherit; max-width: 100%; }
[data-place] { cursor: pointer; }
.hopper-letter { position: absolute; z-index: 9; display: grid; place-items: center; width: 1.45em; height: 1.45em;
  border-radius: 50%; background: #f4b860; color: #2b1d00; font: 700 12px/1 system-ui; pointer-events: none; }
</style>
<script>
{
  const points = ${letters};
  const tell = (what) => parent.postMessage(what, "*");
  addEventListener("click", ({ target }) => {
    if (!(target instanceof Element)) return;
    // What can be worked is worked, and a note starts beside it.
    if (target.closest("button, input, select, textarea, a, label, summary")) return;
    const part = target.closest("[data-place]");
    if (part) tell({ place: part.getAttribute("data-place") });
  }, true);
  const badges = new Map();
  const plain = (text) => text.replace(/\\s+/g, " ").trim().toLowerCase();
  const put = () => {
    const parts = [...document.querySelectorAll("[data-place]")];
    for (const [letter, label] of Object.entries(points)) {
      const named = (fits) => parts.find((one) => fits(plain(one.getAttribute("data-place"))));
      const want = plain(label);
      const part = named((name) => name === want) || named((name) => name.includes(want));
      let badge = badges.get(letter);
      if (!badge) {
        badge = document.createElement("span");
        badge.className = "hopper-letter";
        badge.textContent = letter;
        document.documentElement.append(badge);
        badges.set(letter, badge);
      }
      const box = part && part.getBoundingClientRect();
      badge.hidden = !box || box.width === 0;
      badge.style.display = badge.hidden ? "none" : "";
      if (!box) continue;
      badge.style.left = Math.max(0, Math.min(box.right + scrollX - 12, innerWidth - 20)) + "px";
      badge.style.top = Math.max(0, box.top + scrollY - 8) + "px";
    }
  };
  addEventListener("DOMContentLoaded", () => {
    new ResizeObserver(() => {
      tell({ height: Math.ceil(document.body.getBoundingClientRect().height) });
      put();
    }).observe(document.body);
    new MutationObserver(put).observe(document.body, { childList: true, subtree: true });
  });
}
</script>
<body>${html}`;
}

/**
 * What an agent made itself. Its frame has an origin of its own, so it reaches neither the app, nor the sign-in, nor
 * the network. Two things come out: how tall it is, and the label of a part that the person pressed.
 */
function OwnPage({
  name,
  html,
  points,
  hidden,
  onPlace,
}: {
  name: string;
  html: string;
  points: Record<string, string>;
  hidden: boolean;
  onPlace: (label: string) => void;
}) {
  const frame = useRef<HTMLIFrameElement>(null);
  const [height, setHeight] = useState(0);
  const [page] = useState(() => dressed(html, points, getComputedStyle(document.body).fontSize));
  const placed = useRef(onPlace);
  placed.current = onPlace;
  useEffect(() => {
    const hear = ({ source, data }: MessageEvent) => {
      if (source !== frame.current?.contentWindow) return;
      if (typeof data?.height === "number" && data.height > 0) {
        setHeight(Math.min(data.height, 1600));
      }
      // Only while the person is in it, so that a page cannot start a note by itself.
      if (typeof data?.place === "string" && document.activeElement === frame.current) {
        placed.current(data.place.slice(0, 120));
      }
    };
    window.addEventListener("message", hear);
    return () => window.removeEventListener("message", hear);
  }, []);
  return (
    <iframe
      ref={frame}
      class="walk-own"
      title={name}
      sandbox="allow-scripts"
      srcdoc={page}
      hidden={hidden}
      style={{ height: `${height}px` }}
    />
  );
}

// ---- code

const TAB = "    ";

/** What does not fit goes on under its own line, a little further in. */
export const hanging = (written: string) => {
  const text = written.replace(/\t/g, TAB);
  const indent = text.length - text.trimStart().length + 2;
  return { paddingLeft: `${indent}ch`, textIndent: `-${indent}ch` };
};

const WORDS =
  /("""[^"]*"""|"""[^"]*$|\/\*\*.*|\/\/.*|--\s.*|#\s.*)|("[^"]*"|'[^']*')|\b(import|from|export|const|let|function|async|await|return|if|else|elif|for|while|in|of|new|class|def|with|not|and|or|is|None|True|False|create|table|index|alter|add|column|select|insert|into|update|set|delete|where|order|by|on|values|primary|key|references|check|null|unique|integer|text|fn|func|pub|struct|type|interface)\b/g;

/** Enough colour to read by: comments, texts and the words of the usual languages. */
export function coloured(written: string): ComponentChildren[] {
  const text = written.replace(/\t/g, TAB);
  const parts: ComponentChildren[] = [];
  let from = 0;
  for (const found of text.matchAll(WORDS)) {
    const look = found[1] ? "comment" : found[2] ? "text" : "word";
    parts.push(text.slice(from, found.index), <span class={`code-${look}`}>{found[0]}</span>);
    from = found.index + found[0].length;
  }
  return [...parts, text.slice(from)];
}

const Size = ({ added, removed }: { added: number; removed: number }) => (
  <span class="walk-size">
    <span class="plus">+{added}</span> <span class="minus">−{removed}</span>
  </span>
);

/** Code that an agent named. It is never copied, so it is as it is in git. */
function CodeThing({ thing, stop, index }: { thing: Thing; stop: number; index: number }) {
  const { walk } = useWalking();
  const path = thing.versions.at(-1)?.file ?? "";
  const changed = fileOf(walk, path);
  const [other, setOther] = useState<FileChange | null>(null);
  const [lost, setLost] = useState(false);
  useEffect(() => {
    if (changed) return;
    fetch(`/walk/${walk.id}/source/${path}`).then(async (answer) => {
      if (!answer.ok) return setLost(true);
      const lines = (await answer.text()).replace(/\n$/, "").split("\n");
      setOther({
        path,
        kind: "Unchanged",
        added: 0,
        removed: 0,
        lines: lines.map((text, at) => ({ key: `n${at + 1}`, number: at + 1, sign: " ", text })),
      });
    });
  }, [changed, path, walk]);
  const file = changed ?? other;
  // The same one each time, or drawing it would start drawing it again.
  const instead = useMemo((): Thing => {
    const { text, points } = thing.versions[0];
    const words = text ?? `${path || "The file"} is not there.`;
    return { ...thing, kind: "text", versions: [{ name: "", text: words, points }] };
  }, [thing, path]);
  if (lost) return <Shown thing={instead} stop={stop} index={index} />;
  if (!file) return null;
  return (
    <CodeFile
      file={file}
      stop={stop}
      points={Object.assign({}, ...thing.versions.map((one) => one.points))}
      asked={thing.lines}
      id={`${stop}/${index}`}
      called={thing.name}
    />
  );
}

const NEAR = 2;

export function CodeFile({
  file,
  stop,
  points,
  asked,
  id,
  folded = false,
  called,
  stops,
}: {
  file: FileChange;
  stop: number;
  points?: Record<string, string>;
  asked?: string | undefined;
  /** What it is known by where its letters are told. */
  id?: string;
  folded?: boolean;
  /** What the agent calls it. */
  called?: string;
  /** Says which stop shows it. */
  stops?: ComponentChildren;
}) {
  const { kept, write, tell, walk } = useWalking();
  const on = `file:${file.path}`;
  const noted = kept.notes.some(({ place }) => place.on === on);
  const [open, setOpen] = useState(!folded || noted);
  const wantedPlaces = JSON.stringify(points ?? {});
  const { parts, marks, found } = useMemo(() => {
    const shown = id ? part(file, asked) : hunks(file);
    const letters: [string, string][] = Object.entries(JSON.parse(wantedPlaces));
    const marked: Marks = {};
    const times: Found = {};
    for (const [letter, wanted] of letters) {
      // What is on the page first, and then the rest of the file.
      const near = find(codeSpots(shown.flat()), wanted);
      const fit = near.times > 0 ? near : find(codeSpots(file.lines), wanted);
      times[letter] = fit.times;
      for (const { key } of fit.spots) marked[key] = [...(marked[key] ?? []), letter];
      const first = file.lines.findIndex(({ key }) => key === fit.spots[0]?.key);
      if (near.times > 0 || first < 0) continue;
      const until = first + fit.spots.length + NEAR;
      shown.push(file.lines.slice(Math.max(0, first - NEAR), until));
    }
    return { parts: shown, marks: marked, found: times };
  }, [file, asked, wantedPlaces, id]);
  useEffect(() => {
    if (id) tell(id, found);
  }, [id, found, tell]);
  const root = usePointed(
    (letter) => points !== undefined && letter in points,
    () => setOpen(true),
  );
  const name = fileName(file.path);
  return (
    <section
      class={open ? "walk-file open" : "walk-file"}
      id={`file-${file.path}`}
      aria-label={file.path}
      ref={(element) => {
        root.current = element;
      }}
    >
      <header>
        <button type="button" class="walk-fold" aria-expanded={open} onClick={() => setOpen(!open)}>
          <FoldIcon />
          <span class="walk-path">
            {called && called !== name && called !== file.path && (
              <strong class="walk-name">{called}</strong>
            )}
            <span class="quiet">{file.path.slice(0, -name.length)}</span>
            <strong>{name}</strong>
          </span>
          {file.kind !== "Changed" && <span class="state state-ready">{file.kind}</span>}
          {file.kind !== "Unchanged" && <Size added={file.added} removed={file.removed} />}
        </button>
        {stops}
        {!kept.went && (
          <button
            type="button"
            class="button small"
            aria-label={`Note on ${name}`}
            onClick={() => {
              setOpen(true);
              write(codePlace(file, [], stop));
            }}
          >
            Note
          </button>
        )}
      </header>
      {open && (
        <>
          <NotesAt on={on} />
          <div class="walk-code">
            {parts.map((lines, index) => (
              <Hunk
                key={`${walk.id} ${index} ${lines[0]?.key}`}
                file={file}
                lines={lines}
                marks={marks}
                stop={stop}
                gap={index > 0}
              />
            ))}
            {file.lines.length === 0 && <p class="walk-far">Empty</p>}
          </div>
        </>
      )}
    </section>
  );
}

function Hunk({
  file,
  lines,
  marks,
  stop,
  gap,
}: {
  file: FileChange;
  lines: CodeLine[];
  marks: Marks;
  stop: number;
  gap: boolean;
}) {
  const on = `file:${file.path}`;
  const keys = lines.map(({ key }) => key);
  const place = (some: string[]) =>
    codePlace(
      file,
      lines.filter(({ key }) => some.includes(key)),
      stop,
    );
  const { chosen, noted, choose, stretch } = useChoosing(on, keys, place);
  return (
    <div class={gap ? "walk-hunk gap" : "walk-hunk"}>
      {lines.map(({ key, number, sign, text }, index) => {
        const looks = ["walk-line", LOOKS[sign]];
        if (marks[key]) looks.push("marked");
        if (chosen.includes(key)) looks.push("chosen");
        if (noted.includes(key)) looks.push("noted");
        // A letter on several lines is written once, at the first.
        const before = marks[keys[index - 1] ?? ""] ?? [];
        const fresh = marks[key]?.filter((letter) => !before.includes(letter)) ?? [];
        return (
          <div key={key}>
            {/* biome-ignore lint/a11y/noStaticElementInteractions: the button in it does the same */}
            {/* biome-ignore lint/a11y/useKeyWithClickEvents: the button in it does the same */}
            <div
              class={looks.join(" ")}
              data-marks={marks[key]?.join(" ")}
              onClick={() => !selecting() && choose(key)}
            >
              <button type="button" class="walk-line-number" aria-label={`Note on line ${number}`}>
                {number}
              </button>
              <span class="walk-sign">{sign}</span>
              <code style={hanging(text)}>{coloured(text)}</code>
              {fresh.length > 0 && <Letters of={fresh} />}
            </div>
            <NotesAt on={on} last={key} stretch={stretch} />
          </div>
        );
      })}
    </div>
  );
}

export { many, Size, toStop };
