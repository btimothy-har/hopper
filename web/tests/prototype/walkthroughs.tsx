import { change, type Walkthrough } from "../../src/walkthrough";
import { payPage } from "./walkthrough-pay-page";
import {
  BenBuys,
  LastPacketBefore,
  LastPacketNow,
  MailWay,
  PaidForNothing,
  PayAfter,
  PayBefore,
  ProductAfter,
  ProductBefore,
  ReceiptMail,
  TooLate,
  WeekEarly,
  WeekLate,
} from "./walkthrough-pictures";
import { TRY_THE_HOLD } from "./walkthrough-try";

const HOLD: Walkthrough = {
  id: "hold-stock",
  kind: "change",
  title: "Hold the stock while somebody pays",
  by: "plover",
  guide: "plover",
  number: "#18",
  channel: "checkout",
  begun: [
    {
      place: { file: "src/stock/holds.ts", line: "n7", to: "n8" },
      text: "Can one person keep the last packet all day like this?",
      answer:
        "Yes, by opening the page again and again. I can stop after three holds for an order. Shall I?",
    },
  ],
  stops: [
    {
      id: "why",
      title: "Two people could buy the last packet",
      words: [
        {
          text: "Stock went down only after a payment. Two people on the pay page both saw the last packet, and both paid.",
        },
        { text: "Now the packet is kept for whoever opens the pay page first, for 15 minutes." },
      ],
      shows: [
        {
          kind: "drawing",
          panels: [
            { name: "Before", drawing: <LastPacketBefore /> },
            { name: "Now", drawing: <LastPacketNow /> },
          ],
        },
      ],
    },
    {
      id: "hold",
      title: "A hold ends by itself",
      words: [
        {
          text: "A hold is a row with an order, a tea and the time it ends. While Ana pays, the shop says that none is free.",
        },
        {
          mark: "A",
          text: "What is free is now the stock less what is held. A hold that is over no longer counts, so nothing has to run on time to free it.",
        },
        {
          mark: "B",
          text: "Looking and holding are one transaction. Two people cannot both get the last packet.",
        },
        {
          mark: "C",
          text: "Opening the pay page again starts the 15 minutes again. I did not limit how often.",
        },
      ],
      shows: [
        {
          kind: "output",
          from: "Run at 14:47",
          command: "curl localhost:3000/api/teas/silver-needle",
          before: `{
  "tea": "silver-needle",
  "price": 1800,
  "stock": 1,
  "free": 1
}`,
          now: `{
  "tea": "silver-needle",
  "price": 1800,
  "stock": 1,
  "free": 0
}`,
        },
        { kind: "file", path: "src/stock/count.ts" },
        { kind: "file", path: "src/stock/holds.ts" },
        { kind: "file", path: "migrations/0007_holds.sql", folded: true },
      ],
    },
    {
      id: "pay",
      title: "No hold, no charge",
      words: [
        {
          mark: "A",
          text: "The card is charged only while the hold lasts. Whoever comes back after an hour is told, and pays nothing.",
        },
        { mark: "B", text: "The second declined card gives the packets back." },
        {
          mark: "C",
          text: "After a payment the stock goes down and the hold goes, both or neither.",
        },
      ],
      shows: [
        {
          kind: "pictures",
          from: "Pictures from 14:50",
          steps: [
            { caption: "10:00 Ana opens Pay", before: <PayBefore />, now: <PayAfter /> },
            { caption: "10:20 Ben buys the packet", before: <BenBuys />, now: <BenBuys /> },
            { caption: "11:00 Ana pays", before: <PaidForNothing />, now: <TooLate /> },
          ],
        },
        { kind: "file", path: "src/checkout/pay.ts" },
      ],
    },
    {
      id: "page",
      title: "The page says how long",
      words: [
        {
          mark: "A",
          text: "The buyer sees how long the tea is kept. It counts in whole minutes, so that nobody feels hurried.",
        },
        { mark: "B", text: "The button has the amount. That was not in the ticket." },
        { text: "Any card number works. One that starts with 4000 is declined." },
      ],
      shows: [
        { kind: "running", name: "Pay page", before: payPage(false), now: payPage(true) },
        { kind: "file", path: "src/checkout/PayPage.tsx", folded: true },
      ],
    },
    {
      id: "try",
      title: "Try it with two people",
      words: [
        {
          text: "One packet, two buyers, and the same rules as the code. Let Ana open the pay page, and then Ben.",
        },
        {
          text: "The tests try the same: the last packet, a declined card, a page left open, and paying too late.",
        },
      ],
      shows: [
        { kind: "page", name: "Two people and one packet", html: TRY_THE_HOLD },
        { kind: "file", path: "src/checkout/pay.test.ts", folded: true },
      ],
    },
  ],
  files: [
    change(
      "migrations/0007_holds.sql",
      "New",
      `
@@ 0 1
+-- Packets that somebody is paying for right now.
+create table holds (
+  order_id  integer not null references orders (id),
+  tea_id    integer not null references teas (id),
+  packets   integer not null check (packets > 0),
+  ends_at   integer not null,
+  primary key (order_id, tea_id)
+);
+
+create index holds_by_tea on holds (tea_id, ends_at);`,
    ),
    change(
      "src/checkout/PayPage.tsx",
      "Changed",
      `
@@ 1 1
 import { useLoaded } from "../ui/useLoaded";
-import { pay } from "./pay";
+import { useCountdown } from "../ui/useCountdown";
+import { pay, startPaying } from "./pay";
+import { TooLate } from "./TooLate";
 
@@ 14 16
 export function PayPage({ order }: { order: Order }) {
+  const held = useLoaded(() => startPaying(order));
+  const left = useCountdown(held.endsAt);
+  if (left === 0) return <TooLate order={order} />;
+
   return (
     <Form onSubmit={(card) => pay(order, card)}>
+      <p class="held">Kept for you for {minutes(left)}</p>  ⟦A⟧
       <Lines of={order} />
       <CardFields />
-      <button>Pay</button>
+      <button>Pay {money(order.total)}</button>  ⟦B⟧
     </Form>
   );
 }`,
    ),
    change(
      "src/checkout/pay.test.ts",
      "Changed",
      `
@@ 31 31
 });
 
+test("the last packet goes to one of two people", () => {
+  stock(silverNeedle, 1);
+  expect(startPaying(ana)).toHaveProperty("endsAt");
+  expect(startPaying(ben)).toEqual({ soldOut: silverNeedle });
+});
+
+test("the second declined card frees the packet", async () => {
+  stock(silverNeedle, 1);
+  startPaying(ana);
+  await pay(ana, declinedCard);
+  expect(freeOf(silverNeedle)).toBe(0);
+  await pay(ana, declinedCard);
+  expect(freeOf(silverNeedle)).toBe(1);
+});
+
+test("a page left open frees the packet after 15 minutes", () => {
+  stock(silverNeedle, 1);
+  startPaying(ana);
+  clock.forward({ minutes: 15 });
+  expect(freeOf(silverNeedle)).toBe(1);
+});
+
+test("nothing is charged once the hold is over", async () => {
+  startPaying(ana);
+  clock.forward({ minutes: 16 });
+  expect(await pay(ana, goodCard)).toEqual({ ok: false, why: "too-late" });
+  expect(provider.charges).toEqual([]);
+});`,
    ),
    change(
      "src/checkout/pay.ts",
      "Changed",
      `
@@ 1 1
 import { db } from "../db";
+import { TRIES_BEFORE_TRANSFER } from "../settings";
+import { hold, isHeld, release } from "../stock/holds";
 import { takeFromStock } from "../stock/take";
 import { provider } from "./provider";
 
+/** Runs when the pay page opens. */
+export const startPaying = (order: Order) => hold(order, Date.now());
+
 export async function pay(order: Order, card: CardToken) {
+  if (!isHeld(order.id, Date.now())) {  ⟦A⟧
+    return { ok: false, why: "too-late" };  ⟦A⟧
+  }  ⟦A⟧
+
   const answer = await provider.charge(order.total, card, { once: order.id });
-  if (!answer.ok) return { ok: false, why: answer.reason };
+  if (!answer.ok) {
+    if (answer.tries >= TRIES_BEFORE_TRANSFER) release(order.id);  ⟦B⟧
+    return { ok: false, why: answer.reason };
+  }
 
-  takeFromStock(order);
+  db.transaction(() => {  ⟦C⟧
+    takeFromStock(order);  ⟦C⟧
+    release(order.id);  ⟦C⟧
+  });  ⟦C⟧
   return { ok: true };
 }`,
    ),
    change(
      "src/jobs/nightly.ts",
      "Changed",
      `
@@ 9 9
 export function nightly() {
   db.sessions.deleteWhere({ endsAt: { before: Date.now() } });
+  db.holds.deleteWhere({ endsAt: { before: Date.now() } });
   db.searches.deleteOlderThan({ days: 30 });
 }`,
    ),
    change(
      "src/settings.ts",
      "Changed",
      `
@@ 6 6
 export const FREE_SHIPPING_FROM = 40;
 
+/** How long packets are kept for somebody who pays. */
+export const HOLD_MINUTES = 15;
+
 export const TRIES_BEFORE_TRANSFER = 2;`,
    ),
    change(
      "src/stock/count.ts",
      "Changed",
      `
@@ 1 1
 import { db } from "../db";
 
-/** Packets in stock. */
-export function freeOf(tea: TeaId) {
-  return db.stock.get(tea).packets;
+/** Packets in stock that nobody is paying for. */
+export function freeOf(tea: TeaId, now = Date.now()) {
+  const held = db.holds.sum("packets", { tea, endsAt: { after: now } });  ⟦A⟧
+  return db.stock.get(tea).packets - held;  ⟦A⟧
 }`,
    ),
    change(
      "src/stock/holds.ts",
      "New",
      `
@@ 0 1
+import { db } from "../db";
+import { HOLD_MINUTES } from "../settings";
+import { freeOf } from "./count";
+
+/** Keeps an order's packets while its buyer pays. */
+export function hold(order: Order, now: number) {
+  return db.transaction(() => {  ⟦B⟧
+    release(order.id);  ⟦C⟧
+    const short = order.lines.find((line) => freeOf(line.tea, now) < line.packets);
+    if (short) return { soldOut: short.tea };
+
+    const endsAt = now + HOLD_MINUTES * 60_000;
+    for (const line of order.lines) {
+      db.holds.add({ order: order.id, tea: line.tea, packets: line.packets, endsAt });
+    }
+    return { endsAt };
+  });
+}
+
+export const isHeld = (order: OrderId, now: number) =>
+  db.holds.some({ order, endsAt: { after: now } });
+
+/** Gives the packets back. Twice does no harm. */
+export const release = (order: OrderId) => db.holds.deleteWhere({ order });`,
    ),
  ],
};

const RECEIPTS: Walkthrough = {
  id: "mail-receipts",
  kind: "plan",
  title: "Receipts by email",
  by: "swift",
  guide: "swift",
  number: "#16",
  channel: "checkout",
  stops: [
    {
      id: "mail",
      title: "What the buyer gets",
      words: [
        { text: "One mail for each paid order, with what was bought and what it cost." },
        {
          mark: "A",
          text: "The prices are those of the day of the order, also when they change later.",
        },
        { mark: "B", text: "An answer to the mail reaches the shop's own inbox." },
      ],
      shows: [{ kind: "drawing", panels: [{ drawing: <ReceiptMail /> }] }],
    },
    {
      id: "way",
      title: "When a mail does not go out",
      words: [
        {
          text: "The receipt is kept first and sent after that. A mail that fails never stops an order.",
        },
        { text: "It is tried three times. Then you hear of it in #checkout." },
      ],
      shows: [{ kind: "drawing", panels: [{ drawing: <MailWay /> }] }],
    },
    {
      id: "decided",
      title: "What was decided",
      words: [{ text: "The first one is yours. The others are mine." }],
      shows: [
        {
          kind: "rows",
          look: "decided",
          rows: [
            { id: "d1", name: "Sender", text: "orders@tea-shop.example", instead: "shop@" },
            {
              id: "d2",
              name: "Look",
              text: "Plain text with a small table",
              instead: "A designed mail with pictures",
            },
            {
              id: "d3",
              name: "Old orders",
              text: "Get no receipt",
              instead: "Send one for the last 30 days",
            },
          ],
        },
      ],
    },
    {
      id: "where",
      title: "Where it changes",
      words: [{ text: "Two new files and two changed ones. The payment itself stays as it is." }],
      shows: [
        {
          kind: "rows",
          look: "files",
          rows: [
            { id: "f1", name: "src/mail/receipt.ts", text: "New. Writes the mail from an order." },
            { id: "f2", name: "src/mail/outbox.ts", text: "New. Sends, and tries again." },
            { id: "f3", name: "src/checkout/pay.ts", text: "Keeps the receipt with the payment." },
            { id: "f4", name: "src/jobs/often.ts", text: "Looks for mails to send each minute." },
          ],
        },
      ],
    },
    {
      id: "done",
      title: "Done when",
      words: [{ text: "Somebody else checks these before you get it." }],
      shows: [
        {
          kind: "rows",
          look: "holds",
          rows: [
            { id: "h1", name: "A paid order", text: "sends one mail, never two." },
            {
              id: "h2",
              name: "The mail service is down",
              text: "and the order still goes through.",
            },
            { id: "h3", name: "A price changes", text: "and an old receipt stays the same." },
          ],
        },
      ],
    },
  ],
  files: [],
};

const DELIVERY: Walkthrough = {
  id: "delivery-day",
  kind: "pull",
  title: "Show the delivery day on the product page",
  by: "Robin",
  guide: "lark",
  number: "Pull request 52",
  channel: "checkout",
  stops: [
    {
      id: "page",
      title: "One new line on the page",
      words: [
        { mark: "A", text: "Under the price, the page says which day the tea arrives." },
        { text: "Robin writes that people ask for this by mail about ten times a week." },
      ],
      shows: [
        {
          kind: "pictures",
          from: "Pictures from 14:36",
          steps: [
            { caption: "The product page", before: <ProductBefore />, now: <ProductAfter /> },
          ],
        },
        { kind: "file", path: "src/product/ProductPage.tsx" },
      ],
    },
    {
      id: "day",
      title: "How the day is counted",
      words: [
        {
          mark: "A",
          text: "Before two o'clock a parcel leaves the same day, after that the next day.",
        },
        { mark: "B", text: "It takes one day more, and a weekend is skipped at the end." },
        { text: "A late order on a Friday comes out a day too early. No test covers it." },
      ],
      shows: [
        {
          kind: "drawing",
          panels: [
            { name: "Thursday, 10:00", drawing: <WeekEarly /> },
            { name: "Friday, 15:00", drawing: <WeekLate /> },
          ],
        },
        { kind: "file", path: "src/delivery/day.ts" },
        { kind: "file", path: "src/delivery/day.test.ts", folded: true },
      ],
    },
  ],
  files: [
    change(
      "src/delivery/day.test.ts",
      "New",
      `
@@ 0 1
+import { deliveryDay } from "./day";
+
+test("a morning order arrives the next day", () => {
+  expect(deliveryDay(at("Thu 10:00"))).toEqual(day("Fri"));
+});
+
+test("nothing arrives on a weekend", () => {
+  expect(deliveryDay(at("Fri 10:00"))).toEqual(day("Mon"));
+});`,
    ),
    change(
      "src/delivery/day.ts",
      "New",
      `
@@ 0 1
+const LAST_HOUR = 14;
+
+/** The day a parcel arrives that is ordered now. */
+export function deliveryDay(now: Date) {
+  const day = new Date(now);
+  if (now.getHours() >= LAST_HOUR) addDay(day);  ⟦A⟧
+  addDay(day);  ⟦B⟧
+  while (isWeekend(day)) addDay(day);  ⟦B⟧
+  return day;
+}
+
+const addDay = (day: Date) => day.setDate(day.getDate() + 1);
+const isWeekend = (day: Date) => day.getDay() === 0 || day.getDay() === 6;`,
    ),
    change(
      "src/product/ProductPage.tsx",
      "Changed",
      `
@@ 1 1
+import { deliveryDay } from "../delivery/day";
 import { money } from "../ui/money";
 
@@ 12 13
       <h1>{tea.name}</h1>
       <p>
         {tea.size} · {money(tea.price)}
       </p>
+      <p class="arrives">  ⟦A⟧
+        With you on <strong>{longDay(deliveryDay(new Date()))}</strong>  ⟦A⟧
+      </p>  ⟦A⟧
       <AddToBasket tea={tea} />`,
    ),
    change(
      "src/styles/product.css",
      "Changed",
      `
@@ 22 22
 .price {
   color: var(--soft);
 }
+
+.arrives {
+  color: var(--leaf);
+}`,
    ),
  ],
  suggested: [
    {
      by: "lark",
      place: { file: "src/delivery/day.ts", line: "n8" },
      text: "Ordered on a Friday at 15:00, this says Monday. The parcel leaves on Monday, so it arrives on Tuesday. The weekend has to be skipped before the day on the road is added, too.",
    },
    {
      by: "lark",
      place: { file: "src/delivery/day.ts", line: "n6" },
      text: "`getHours` is the hour of the visitor's own clock. Somebody abroad gets another day than the shop means.",
    },
  ],
};

export const walkthroughs = [HOLD, RECEIPTS, DELIVERY];
