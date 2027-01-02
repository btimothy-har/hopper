import type { Note } from "../../src/outbox";

export const REPLY = `Thank you for asking, and for bringing friends along.

We will not ship to the islands this year. The only carrier that goes there needs nine days, and green tea does not take that well in summer.

If that changes we will say so in this issue, so it stays open.`;

export const REPLY_AGAIN = `Thank you for asking, and for bringing friends along.

We cannot ship to the islands for now. The only carrier that goes there needs nine days, and green tea does not take that well in summer.

Black tea and herbal tea would be fine on the way. Would that help you?

If that changes we will say so in this issue, so it stays open.`;

export const MAIL = `Dear Ms Marsh,

Please print 200 copies of the spring notebook, on the same paper as last year. The pages are in the folder that you gave us.

We will pay within 14 days of delivery, and at the latest on 30 April.

Invoices now go to invoices@example.com. The old address stops working at the end of January.

Kind regards
Field notes`;

export const NOTES_BEFORE = `## What is new

- **Guest baskets are merged into the account's basket.** The amounts of the same tea are added.
- **The product page shows when little is left.** It says *few left* below five packets.
- **Search by kind of tea.** Green, black, oolong and herbal.
- **Photos are a tenth of their size.** Pages with many of them open at once.

## What works better

- Prices are rounded the same way in the basket, at the checkout and on the receipt.
- The checkout no longer takes nine seconds on Fridays.
- The back button keeps the filter that you chose.
- A tea that is sold out stays in the basket, and says so.

## Before you upgrade

1. Run \`shop migrate\`. It takes about a minute for ten thousand orders, and the shop can stay open.
2. Set \`STOCK_FROM=warehouse\`. Without it the page shows the numbers of the shop, as before.
3. Empty the cache of your pages once, or old photos are still shown for a day.

## What goes away

- \`GET /basket/guest\` answers until 2.6 and is gone after that. Use \`GET /basket\`.
- The setting \`ROUND_PRICES\` does nothing any more, and can be removed.

## Thank you

Ana Brook, Mika Sund and Tomas Reed wrote down what they saw, which made most of this possible.`;

export const NOTES_NOW = NOTES_BEFORE.replace(
  "**Guest baskets are merged into the account's basket.** The amounts of the same tea are added.",
  "**Your basket stays when you sign in.** What you chose before is added to what was there.",
).replace(
  "Pages with many of them open at once.",
  "Pages with many of them open at once, on old phones too.",
);

export const REVIEW = `Taking the stock from the warehouse is right, and the tests are a good start. Two things have to change before this can go in: a product with no stock entry breaks the page, and the number is read once for each packet.

The rest are smaller, and some are questions.`;

const note = (id: string, path: string, from: number, code: string[], text: string): Note => ({
  id,
  path,
  from,
  code,
  text,
});
const STOCK = "src/stock/warehouse.ts";
const PAGE = "src/product/page.ts";
const TEST = "tests/stock.test.ts";
const SETTINGS = "src/settings.ts";

export const REVIEW_NOTES: Note[] = [
  note(
    "a",
    STOCK,
    12,
    [
      "+export async function stockOf(tea: TeaId) {",
      "+  const entry = await warehouse.find(tea);",
      "+  return entry.count;",
    ],
    "`find` answers `undefined` for a tea that the warehouse has never had. Then the whole page breaks. Please take that as 0.",
  ),
  note(
    "b",
    STOCK,
    19,
    ["+  for (const packet of packets) {", "+    total += await stockOf(packet.tea);", "+  }"],
    "This asks the warehouse once for each packet. A basket of 30 takes three seconds here. `warehouse.findAll` takes a list.",
  ),
  note(
    "c",
    STOCK,
    31,
    ["+const cache = new Map<TeaId, number>();"],
    "Nothing ever empties this, so a tea that is sold out stays on sale until the next restart.",
  ),
  note(
    "d",
    STOCK,
    44,
    ["+    throw new Error('stock');"],
    "This is a bad message. Which tea was it?",
  ),
  note(
    "e",
    PAGE,
    27,
    [
      " const count = await stockOf(tea);",
      "-if (count < 5) show('few left');",
      "+if (count <= 5) show('few left');",
    ],
    "We said below five, so this was right before. Was it changed on purpose?",
  ),
  note(
    "f",
    PAGE,
    40,
    ['+  <span class="stock">{count} left</span>'],
    "The number should not be shown: shops that compete with us read these pages.",
  ),
  note("g", PAGE, 58, ["+// TODO ask somebody"], "Ask what? Please write it down or take it out."),
  note(
    "h",
    TEST,
    8,
    ["+test('stock', async () => {", "+  expect(await stockOf('sencha')).toBe(12);"],
    "This reads the real warehouse, and fails on the day somebody buys a packet. `fakeWarehouse()` is made for it.",
  ),
  note(
    "i",
    TEST,
    21,
    ["+test.skip('no entry', async () => {"],
    "This is the case from above. It should run.",
  ),
  note(
    "j",
    SETTINGS,
    14,
    ["+  stockFrom: process.env.STOCK_FROM ?? 'warehouse',"],
    "With this, shops that have no warehouse break when they upgrade. `shop` would be the safer start.",
  ),
];

/** The one about the message, after somebody said that it is too harsh. */
export const NOTE_AGAIN =
  "Could the message say which tea it was? That helps whoever finds it in the log.";
