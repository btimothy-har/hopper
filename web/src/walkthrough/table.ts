import type { Place } from "./places";

export interface TableData {
  head: string[];
  rows: string[][];
}

const RULE = /^[\s|:-]+$/;

function readMarkdown(lines: string[]): string[][] {
  return lines
    .filter((line) => line.trim() && !RULE.test(line))
    .map((line) =>
      line
        .trim()
        .replace(/^\||\|$/g, "")
        .split("|")
        .map((cell) => cell.trim()),
    );
}

/** CSV: a cell in quotes may have separators, line ends and, written twice, quotes. */
function readSeparated(text: string, separator: string): string[][] {
  const rows: string[][] = [];
  let row: string[] = [];
  let cell = "";
  let quoted = false;
  const endCell = () => {
    row.push(cell.trim());
    cell = "";
  };
  for (let index = 0; index < text.length; index += 1) {
    const sign = text.charAt(index);
    if (quoted) {
      if (sign !== '"') cell += sign;
      else if (text[index + 1] === '"') {
        cell += sign;
        index += 1;
      } else quoted = false;
    } else if (sign === '"' && cell.trim() === "") {
      cell = "";
      quoted = true;
    } else if (sign === separator) endCell();
    else if (sign === "\n") {
      endCell();
      rows.push(row);
      row = [];
    } else cell += sign;
  }
  endCell();
  return [...rows, row];
}

/** Reads CSV. Tabs in place of commas and a table in Markdown are taken too, since agents write them. */
export function readTable(text: string): TableData {
  const all = text.trim();
  const lines = all.split(/\r?\n/);
  const first = lines[0] ?? "";
  const [head = [], ...rows] = first.trim().startsWith("|")
    ? readMarkdown(lines)
    : readSeparated(all, first.includes("\t") ? "\t" : ",");
  return { head, rows: rows.filter((row) => row.some(Boolean)) };
}

/** The number in a cell, with its sign of a currency or its unit: `1,808`, `1 808` and `31 ms` are some. */
export function numberIn(cell: string | undefined): number | null {
  const found = /^[^\d-]{0,2}(-?\d[\d ,]*(?:\.\d+)?)\s*[^\d\s]{0,4}$/.exec((cell ?? "").trim());
  return found?.[1] ? Number(found[1].replace(/[ ,]/g, "")) : null;
}

/** Every row is a place, and its first cell is what it is called. */
export const rowsOf = ({ rows }: TableData): Place[] =>
  rows.map((row, index) => ({
    key: `r${index + 1}`,
    number: index + 1,
    text: row[0] ?? "",
    more: row.join(" "),
  }));
