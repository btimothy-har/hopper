import type { Known } from "../../src/walkthrough";

// What Hopper would know by itself. All else is in the payload files, in `walkthroughs/<id>/`.
const base = { kind: "change", channel: "toolbox" } as const;

/** What agents wrote that never saw a walkthrough, as they wrote it. */
const tries = ["search", "report", "limiter", "build"].flatMap((change) =>
  [1, 2, 3].map(
    (run): Known => ({
      kind: "change",
      channel: "tries",
      id: `tries~${change}-${run}`,
      by: `try ${run}`,
      guide: `try ${run}`,
      number: change,
    }),
  ),
);

export const known: Known[] = [
  ...tries,
  { ...base, id: "sales-pipeline", by: "heron", guide: "heron", number: "#21" },
  { ...base, id: "orders-migration", by: "badger", guide: "badger", number: "#22" },
  { ...base, id: "webhook-retries", by: "marten", guide: "marten", number: "#23" },
  { ...base, id: "tidy-cli", by: "wren", guide: "wren", number: "#24" },
  {
    id: "hold-stock",
    kind: "change",
    by: "plover",
    guide: "plover",
    number: "#18",
    channel: "checkout",
    begun: [
      {
        stop: 2,
        file: "src/stock/holds.ts",
        lines: "7-8",
        text: "Can one person keep the last packet all day like this?",
        answer:
          "Yes, by opening the page again and again. I can stop after three holds for an order. Shall I?",
      },
    ],
  },
  {
    id: "mail-receipts",
    kind: "plan",
    by: "swift",
    guide: "swift",
    number: "#16",
    channel: "checkout",
  },
  {
    id: "delivery-day",
    kind: "pull",
    by: "Robin",
    guide: "lark",
    number: "Pull request 52",
    channel: "checkout",
    suggested: [
      {
        stop: 2,
        file: "src/delivery/day.ts",
        lines: "8",
        text: "Ordered on a Friday at 15:00, this says Monday. The parcel leaves on Monday, so it arrives on Tuesday. The weekend has to be skipped before the day on the road is added, too.",
      },
      {
        stop: 2,
        file: "src/delivery/day.ts",
        lines: "6",
        text: "`getHours` is the hour of the visitor's own clock. Somebody abroad gets another day than the shop means.",
      },
    ],
  },
];
