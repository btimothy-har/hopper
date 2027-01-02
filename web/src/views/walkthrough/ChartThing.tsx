import { useState } from "preact/hooks";
import { type ChartData, chartOf, shortNumber } from "../../walkthrough/chart";
import type { Marks, Place } from "../../walkthrough/places";
import { numberIn, type TableData } from "../../walkthrough/table";
import type { Draw } from "../../wire";
import { useChoosing } from "./Places";
import { useWidth } from "./Shown";
import { TableThing } from "./TableThing";

const HEIGHT = 220;
const TOP = 24;
const BOTTOM = 26;
const RIGHT = 8;
/** About how wide a letter of the small print is. */
const LETTER = 7;

/** Where everything stands in the drawing. */
function layout({ series, ticks }: ChartData, rows: string[][], width: number) {
  const low = ticks[0] ?? 0;
  const high = ticks.at(-1) ?? 1;
  const left = Math.max(...ticks.map((tick) => shortNumber(tick).length)) * LETTER + 12;
  const each = Math.max(width - left - RIGHT, 50) / rows.length;
  const down = HEIGHT - TOP - BOTTOM;
  const gap = each > 12 ? 2 : 0;
  const thick = Math.min(24, Math.max(1, (each * 0.8) / series.length - gap));
  const longest = Math.max(...rows.map((row) => (row[0] ?? "").length)) * LETTER + 10;
  const middle = (row: number) => left + each * (row + 0.5);
  return {
    left,
    each,
    down,
    thick,
    middle,
    y: (value: number) => TOP + down - ((value - low) / (high - low || 1)) * down,
    /** Every how manieth row has room for its name. */
    named: Math.ceil(longest / each),
    barAt: (row: number, one: number) =>
      middle(row) - (series.length * (thick + gap) - gap) / 2 + one * (thick + gap),
  };
}

/** A table that is drawn. Its rows are its places, and it can be read as a table too. */
export function ChartThing({
  table,
  tables,
  draw,
  places,
  marks,
}: {
  table: TableData;
  /** Those of all versions. */
  tables: TableData[];
  draw: Draw;
  places: Place[];
  marks: Marks;
}) {
  const { frame, width } = useWidth();
  const [asTable, setAsTable] = useState(false);
  const [over, setOver] = useState<number | null>(null);
  const chart = chartOf(table, tables);
  if (!chart) return <TableThing table={table} places={places} marks={marks} />;
  const row = over === null ? undefined : table.rows[over];
  return (
    <div ref={frame}>
      <div class="chart-legend">
        {row && <strong>{row[0]}</strong>}
        {chart.series.map(({ name, column }, index) => (
          <span key={column}>
            <i class={`series-${index + 1}`} />
            {name} {row && <b>{row[column] || "–"}</b>}
          </span>
        ))}
        <button type="button" class="link" onClick={() => setAsTable(!asTable)}>
          {asTable ? "Chart" : "Numbers"}
        </button>
      </div>
      {asTable ? (
        <TableThing table={table} places={places} marks={marks} />
      ) : (
        width > 0 && (
          <Drawn {...{ table, chart, draw, width, places, marks, over }} onOver={setOver} />
        )
      )}
    </div>
  );
}

function Drawn({
  table: { head, rows },
  chart,
  draw,
  width,
  places,
  marks,
  over,
  onOver,
}: {
  table: TableData;
  chart: ChartData;
  draw: Draw;
  width: number;
  places: Place[];
  marks: Marks;
  over: number | null;
  onOver: (row: number | null) => void;
}) {
  const { left, each, down, thick, middle, y, named, barAt } = layout(chart, rows, width);
  const { lookOf } = useChoosing();
  return (
    // biome-ignore lint/a11y/useSemanticElements: a fieldset is no drawing
    <svg
      class="chart"
      width={width}
      height={HEIGHT}
      role="group"
      aria-label={`${chart.series.map(({ name }) => name).join(", ")} for each ${head[0]}`}
      onPointerLeave={() => onOver(null)}
    >
      {chart.ticks.map((tick) => (
        <g key={tick}>
          <path class="grid" d={`M${left} ${y(tick)}H${width - RIGHT}`} />
          <text class="soft" x={left - 6} y={y(tick) + 4} text-anchor="end">
            {shortNumber(tick)}
          </text>
        </g>
      ))}
      {rows.map((_, index) => {
        const look = lookOf(places[index]?.key ?? "");
        const x = middle(index) - each / 2;
        return look && <rect key={index} class={look} x={x} y={TOP} width={each} height={down} />;
      })}
      {over !== null && (
        <rect class="over" x={middle(over) - each / 2} y={TOP} width={each} height={down} />
      )}
      {chart.series.map(({ column }, one) => {
        const values = rows.map((row) => numberIn(row[column]));
        const look = `series-${one + 1}`;
        if (draw === "lines") {
          const dots = values.flatMap((value, row) =>
            value === null ? [] : [{ x: middle(row), y: y(value) }],
          );
          return (
            <g key={column}>
              <path
                class={`drawn-line ${look}`}
                d={dots.map((dot, index) => `${index ? "L" : "M"}${dot.x} ${dot.y}`).join("")}
              />
              {rows.length <= 16 &&
                dots.map((dot) => <circle key={dot.x} class={look} cx={dot.x} cy={dot.y} r="4" />)}
            </g>
          );
        }
        return values.map(
          (value, row) =>
            value !== null && (
              <rect
                key={`${column} ${row}`}
                class={`bar ${look}`}
                x={barAt(row, one)}
                y={Math.min(y(value), y(0))}
                width={thick}
                height={Math.abs(y(value) - y(0))}
                rx={Math.min(3, thick / 3)}
              />
            ),
        );
      })}
      {rows.map((row, index) => {
        const key = places[index]?.key ?? "";
        return (
          <g key={key} data-place={key}>
            {index % named === 0 && (
              <text class="soft" x={middle(index)} y={HEIGHT - 8} text-anchor="middle">
                {row[0]}
              </text>
            )}
            <rect
              class="hit"
              x={middle(index) - each / 2}
              y={0}
              width={each}
              height={HEIGHT}
              onPointerEnter={() => onOver(index)}
            />
            {marks.get(key)?.map((letter, count) => (
              // biome-ignore lint/a11y/noInteractiveElementToNoninteractiveRole: only a press on the letter in the words comes here
              <g
                key={letter}
                class="drawn-letter"
                role="img"
                aria-label={`Letter ${letter}: ${row[0]}`}
                data-letter={letter}
                // As SVG spells it. With a capital it takes no focus.
                tabindex={-1}
              >
                <circle cx={middle(index) + count * 20} cy={12} r="10" />
                <text x={middle(index) + count * 20} y={16} text-anchor="middle">
                  {letter}
                </text>
              </g>
            ))}
          </g>
        );
      })}
    </svg>
  );
}
