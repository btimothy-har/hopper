import { Fragment } from "preact";
import type { Marks, Place } from "../../walkthrough/places";
import { numberIn, type TableData } from "../../walkthrough/table";
import { Letters } from "./letters";
import { useChoosing } from "./Places";

/** Which cells are not as in the other version. A row is known by what it is called. */
function differences({ rows }: TableData, other: TableData | undefined) {
  if (other === undefined) return () => false;
  const before = new Map(other.rows.map((row) => [row[0], row]));
  const differs = (row: string[], column: number) =>
    column > 0 && (before.get(row[0])?.[column] ?? "") !== (row[column] ?? "");
  const changed = rows.filter((row) => row.some((_, column) => differs(row, column))).length;
  // Where every row of a long table differs, marking them says nothing.
  return changed < rows.length || rows.length < 4 ? differs : () => false;
}

export function TableThing({
  table,
  places,
  marks,
  other,
}: {
  table: TableData;
  places: Place[];
  marks: Marks;
  /** The version that it is compared with. */
  other?: TableData | undefined;
}) {
  const { head, rows } = table;
  const { lookOf, under } = useChoosing();
  const width = Math.max(head.length, ...rows.map((row) => row.length));
  const columns = Array.from({ length: width }, (_, column) => column);
  const isNumeric = columns.map(
    (column) => column > 0 && rows.every((row) => !row[column] || numberIn(row[column]) !== null),
  );
  const differs = differences(table, other);
  const look = (row: string[], column: number) =>
    [isNumeric[column] && "number", differs(row, column) && "differs"].filter(Boolean).join(" ");
  return (
    <div class="thing-table">
      <table>
        <thead>
          <tr>
            {columns.map((column) => (
              <th key={column} scope="col" class={isNumeric[column] ? "number" : undefined}>
                {head[column]}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map((row, index) => {
            const key = places[index]?.key ?? "";
            const letters = marks.get(key);
            const looks = [lookOf(key), letters && "lettered"].filter(Boolean).join(" ");
            const comments = under(key);
            return (
              <Fragment key={key}>
                <tr data-place={key} class={looks || undefined}>
                  <th scope="row">
                    <button
                      type="button"
                      class="place-button row-button"
                      aria-label={`Comment on row ${index + 1}`}
                      aria-keyshortcuts="ArrowUp ArrowDown"
                      tabIndex={index === 0 ? 0 : -1}
                    />
                    {row[0] || "–"} <Letters of={letters} />
                  </th>
                  {columns.slice(1).map((column) => (
                    <td key={column} class={look(row, column)}>
                      {row[column]}
                    </td>
                  ))}
                </tr>
                {comments && (
                  <tr class="row-comments">
                    <td colSpan={width}>
                      <div>{comments}</div>
                    </td>
                  </tr>
                )}
              </Fragment>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}
