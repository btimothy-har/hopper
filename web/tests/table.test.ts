import { expect, test } from "vitest";
import { numberIn, readTable, rowsOf } from "../src/walkthrough/table";

const READ = {
  head: ["day", "sold"],
  rows: [
    ["Mon", "1,808"],
    ["Tue", "9"],
  ],
};

test.each([
  ["CSV", 'day,sold\nMon,"1,808"\nTue,9\n'],
  ["CSV with the line ends of Windows", 'day,sold\r\nMon,"1,808"\r\nTue,9\r\n'],
  ["tabs", "day\tsold\nMon\t1,808\nTue\t9"],
  ["Markdown", "| day | sold |\n| --- | ---: |\n| Mon | 1,808 |\n| Tue | 9 |"],
  ["an empty row between", 'day,sold\nMon,"1,808"\n,\nTue,9'],
])("a table is read from %s", (_case, text) => {
  expect(readTable(text)).toEqual(READ);
});

test("a cell in quotes may have quotes and a line end in it", () => {
  expect(readTable('name,says\nAnn,"She said ""no"",\nand left"').rows).toEqual([
    ["Ann", 'She said "no",\nand left'],
  ]);
});

test("a row is called what its first cell says, and has the others too", () => {
  expect(rowsOf(READ)).toEqual([
    { key: "r1", number: 1, text: "Mon", more: "Mon 1,808" },
    { key: "r2", number: 2, text: "Tue", more: "Tue 9" },
  ]);
});

test.each([
  ["12", 12],
  ["-3.5", -3.5],
  ["1,808", 1808],
  ["1 808", 1808],
  ["31 ms", 31],
  ["€ 4.20", 4.2],
  ["85%", 85],
  ["2026-12-16", null],
  ["12:30", null],
  ["about 12", null],
  ["", null],
  [undefined, null],
])("the number in %j is %j", (cell, expected) => {
  expect(numberIn(cell)).toBe(expected);
});
