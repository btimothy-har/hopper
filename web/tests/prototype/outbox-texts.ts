import type { Remark } from "../../src/wire";
import type { Tickets } from "./outbox-tickets";

// What the agents wrote: each text, its context and what backs it.

export const REPLY = `Hello Mika, and thank you for getting eleven people together.

We will not ship to the islands this year. The only carrier that goes there takes nine days, and green tea loses its taste in a warm van after about five. One parcel for all of you would solve the price, but not that.

Our contract with the carrier we have ends in September. We look at this again then, and the issue stays open until we have.`;

export const REPLY_AGAIN = `Hello Mika, and thank you for getting eleven people together.

We cannot ship green tea to the islands yet. The only carrier that goes there takes nine days, and green tea loses its taste in a warm van after about five. One parcel for all of you would solve the price, but not that.

Black tea and herbal tea would arrive as they left. Would one parcel a month with those help you?

Our contract with the carrier we have ends in September. We look at this again then, and the issue stays open until we have.`;

export const MAIL = `Subject: 200 spring notebooks, and a new address for invoices

Dear Ms Marsh,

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

The rest is smaller. I will look again on the day you push.`;

const remark = (
  path: string,
  first: number,
  code: string[],
  text: string,
  answers: Omit<NonNullable<Remark["answers"]>, "id"> | null = null,
): Remark => ({
  path,
  side: "now",
  first,
  last: first + code.filter((line) => !line.startsWith("-")).length - 1,
  commit: "4f1c2ab".padEnd(40, "0"),
  code,
  text,
  answers: answers && { id: `thread-${first}`, ...answers },
});

export const REVIEW_REMARKS: Remark[] = [
  remark(
    "src/stock/warehouse.ts",
    14,
    ["+  return entry.count;"],
    "`find` answers `undefined` for a tea that the warehouse has never had, and then the page breaks. Please take that as 0.",
  ),
  remark(
    "src/stock/warehouse.ts",
    19,
    ["+  for (const packet of packets) {", "+    total += await stockOf(packet.tea);", "+  }"],
    "A basket of 30 takes three seconds here. `warehouse.findAll` takes a list.",
  ),
  remark(
    "src/stock/warehouse.ts",
    44,
    ["+    throw new Error('stock');"],
    "This is a bad message. Which tea was it?",
  ),
  remark(
    "src/product/page.ts",
    28,
    ["-if (count < 5) show('few left');", "+if (count <= 5) show('few left');"],
    "We said below five, so this was right before. Was it changed on purpose?",
  ),
  remark(
    "tests/stock.test.ts",
    9,
    ["+  expect(await stockOf('sencha')).toBe(12);"],
    "This reads the real warehouse, and fails on the day somebody buys a packet. `fakeWarehouse()` is made for it.",
  ),
  remark(
    "src/settings.ts",
    14,
    ["+  stockFrom: process.env.STOCK_FROM ?? 'warehouse',"],
    "Shops that have no warehouse break when they upgrade. `shop` would be the safer start.",
  ),
];

/** What somebody said of the person's own change, and what the agent wants to answer. */
export const ANSWERS: Remark[] = [
  remark(
    "src/basket/merge.ts",
    22,
    ["+  return [...guest.teas, ...own.teas];"],
    "You are right. The amounts are added now, and a test has two sencha in it. Done in 4f1c2ab.",
    { who: "Nora Lind", text: "If both have sencha, it is in the basket twice." },
  ),
  remark(
    "src/basket/merge.ts",
    31,
    ["+  await baskets.remove(guest.id);"],
    "I would leave it. Merging and removing are one transaction, so when it fails, the guest basket is still there. A copy that stays would be merged again at the next sign-in.",
    { who: "Nora Lind", text: "Should we keep the guest basket for a day, in case this fails?" },
  ),
  remark(
    "src/basket/page.ts",
    57,
    ["-  render(basket);", "+  render(await merged(basket));"],
    "I cannot make it happen on the two phones here. Which one is yours, and how many teas were in the basket?",
    { who: "Nora Lind", text: "The page jumps here on my phone, right after I sign in." },
  ),
];

/** What comes back after a comment on one of them: by the line that it is at, the new words. */
export const REMARKS_AGAIN: Record<string, string> = {
  "src/stock/warehouse.ts 44":
    "Could the message say which tea it was? That helps whoever finds it in the log.",
  "src/basket/merge.ts 31":
    "Good question. I think it is safe: merging and removing are one transaction, so when it fails, the guest basket is still there. A copy that stays would be merged again at the next sign-in. Do you see a case that this misses?",
};

export const PHOTOS =
  "Photos are a tenth of their size since this morning. Tell us if yours still take long.";

/** What an agent writes beside a text, for the person alone. */
export const besides = ({ islands, review, release, printing }: Tickets) => ({
  reply: {
    context: `Says no to shipping to the islands this year, and leaves [the issue](https://github.com/example/tea-shop/issues/57) open. You decided that in #${islands}. New since then, from Mika:

> There are eleven of us now who would order together, so it could be one parcel a month.

That solves the price, but not the nine days on the way. You promise to look at it again in September.`,
    evidence: `- The carrier's written offer of 18 December says 9 days and 14.80 euros a parcel. It is in #${islands}.
- heron asked three carriers there. The other two do not go to the islands.
- That green tea keeps for about five days in the heat is from [our supplier's leaflet](https://example.com/keeping-tea). We have not tried it ourselves.
- The contract ends on 30 September, also in #${islands}.`,
  },
  review: {
    context: `Asks Tomas for two changes before [pull request 63](https://github.com/example/tea-shop/pull/63) goes in. It takes the stock from the warehouse, which #3 needs. It is the second one from Tomas, so the small things are put as questions where they can be.`,
    evidence: `- The error page for a tea without an entry, and 3.1 seconds for a basket of 30 packets on the test warehouse: both in #${review}.
- “Say *few left* below five packets” is in #3.
- \`fakeWarehouse()\` is in [tests/stand-ins.ts, line 40](https://github.com/example/tea-shop/blob/main/tests/stand-ins.ts#L40).
- That some shops have no warehouse is a guess of mine. No ticket says it.`,
  },
  answers: {
    context: `Answers Nora's three comments on [pull request 58](https://github.com/example/tea-shop/pull/58), your change that keeps the basket when somebody signs in (#2). The first is done, the second says no, and the third asks back.`,
    evidence: `- [4f1c2ab](https://github.com/example/tea-shop/commit/4f1c2ab) adds the amounts, and its test fails without the change.
- The transaction is in [src/basket/merge.ts, line 18](https://github.com/example/tea-shop/blob/main/src/basket/merge.ts#L18). I stopped it in the middle once, and the guest basket was still there.
- I tried the page on two phones with one tea and with twelve. I have no older phone to try.`,
  },
  release: {
    context: `Tells everybody what is new in 2.4, and what shops have to do before they upgrade. 212 people get it by mail. You promise that the old basket address answers until 2.6.

You asked whether the photos are fast on old phones too. Yes, I tried it on two.`,
    evidence: `- The list is made from the 23 pull requests in #${release}, and W2 shows how stock is held.
- The migration took 52 seconds on a copy with 10,400 orders, also in #${release}.
- I have not tried whether the shop can stay open while orders come in. The migration locks no table, so I expect it to hold.
- The photos were 4 MB and are 380 KB now, over all 212 of them: #7.
- You decided on 2.6 for the old address on 29 December, in #2.`,
  },
  mail: {
    context: `Orders 200 spring notebooks for 1,240 euros, and says where invoices go from now on. You said yes to the price in #${printing}. Their offer ends on 10 January.`,
    evidence: `- Ms Marsh's offer of 28 December, your yes and the same paper are in #${printing}.
- The old address for invoices stops according to [the provider's notice](https://example.com/notice). I do not know whether others still write there.`,
  },
  photos: {
    context:
      "Tells Ana that the photos are a tenth of their size now. She wrote that they take for ever on her phone. Live since this morning, from #7.",
    evidence: null,
  },
});
