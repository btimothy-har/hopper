import type { Note } from "../../src/outbox";

export const REPLY = `Hello Mika, and thank you for getting eleven people together.

We will not ship to the islands this year. The only carrier that goes there takes nine days, and green tea loses its taste in a warm van after about five. One parcel for all of you would solve the price, but not that.

Our contract with the carrier we have ends in September. We look at this again then, and the issue stays open until we have.`;

export const REPLY_AGAIN = `Hello Mika, and thank you for getting eleven people together.

We cannot ship green tea to the islands yet. The only carrier that goes there takes nine days, and green tea loses its taste in a warm van after about five. One parcel for all of you would solve the price, but not that.

Black tea and herbal tea would arrive as they left. Would one parcel a month with those help you?

Our contract with the carrier we have ends in September. We look at this again then, and the issue stays open until we have.`;

export const MAIL = `Dear Ms Marsh,

Thank you for your offer of 28 December. Please go ahead with it: 200 copies of 96 pages for 1,240 euros, on the same paper as last year. The second week of February suits us well.

We will pay within 14 days of delivery, and at the latest on 30 April.

Please send the invoice to invoices@example.com. The address you have stops working at the end of January.

Kind regards
Field notes`;

export const NOTES_BEFORE = `## What is new

- **Guest baskets are merged into the account's basket.** The amounts of the same tea are added.
- **The product page shows when little is left.** It says *few left* below five packets.
- **Search by kind of tea.** Green, black, oolong and herbal, also together with a price.
- **Larger packets.** 250 g and 500 g, where the tea comes in them.
- **News once a month,** for people who said yes to it.
- **Photos are a tenth of their size.** Pages with many of them open at once.

## What works better

- Prices are rounded the same way in the basket, at the checkout and on the receipt.
- The checkout no longer takes nine seconds on Fridays.
- The back button keeps the filter that you chose.
- A receipt comes by mail within a minute, and not in the next hour.
- The dark theme follows the system.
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

export const REVIEW = `Thank you, this is the right way to do it, and the shop needs it. Two things have to change before it can go in: a tea without an entry breaks the page, and the warehouse is asked once for each packet.

The rest is smaller, and some are questions. I will look again on the day you push.`;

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
    "Nothing ever empties this, so a tea that is sold out stays on sale until the next restart. You were not sure about the cache: I would leave it out for now.",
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
