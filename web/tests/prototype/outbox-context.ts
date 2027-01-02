import type { Fact, Turn } from "../../src/outbox";
import type { Person } from "../../src/wire";
import type { Workspace } from "../browser/workspace";

// What is behind each text: what its agent says of it, what was said before, and the tickets that it rests on.

const MINUTE = 60_000;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;

/** What an agent writes beside a text, for the person alone. */
export interface Context {
  summary: string;
  about: string;
  promise: string | null;
  facts: Fact[];
  thread: Turn[];
}

/** The tickets that the texts come from. Each is a number in its worksite. */
export interface Tickets {
  islands: number;
  review: number;
  release: number;
  printing: number;
}

export function fileTickets(
  workspace: Workspace,
  { shop, notes }: { shop: string; notes: string },
  { foreman, heron, kestrel }: { foreman: Person; heron: Person; kestrel: Person },
): Tickets {
  const you: Person = { kind: "human" };
  const file = (
    worksite: string,
    title: string,
    body: string,
    said: [who: Person, daysAgo: number, text: string][],
  ) => {
    const ticket = workspace.file({ worksite, title, body, labels: [], parent: null }, foreman);
    for (const [who, days, text] of said) {
      workspace.post(ticket.conversation_id, text, who).at = Date.now() - days * DAY;
    }
    return ticket.number;
  };
  return {
    islands: file(
      shop,
      "Ship to the islands",
      "Issue 57 on GitHub, from Mika Sund. The checkout refuses every postcode of the islands.\n\n- Which carriers go there, how long do they take and what do they cost?\n- Does the tea take it?\n- Then an answer for Mika.",
      [
        [
          heron,
          15,
          "I asked three carriers. Two do not go there. The third does: **9 days**, 14.80 euros a parcel up to 2 kg, in its written offer of 18 December.",
        ],
        [
          heron,
          15,
          "How long green tea takes a warm van I could not find out. The leaflet of our supplier says five days above 25 degrees. I have not tried it.",
        ],
        [
          foreman,
          4,
          "So it is the nine days, and not the price. Our contract with the carrier we have ends on 30 September. Until then a second one costs us the discount.",
        ],
        [
          you,
          3,
          "Not this year then. Tell them why, honestly, and do not close the issue. We look again when the contract ends.",
        ],
      ],
    ),
    review: file(
      shop,
      "Look at pull request 63",
      "Tomas takes the stock from the warehouse, which #3 needs. He asked for a review.",
      [
        [
          kestrel,
          0.1,
          "I ran it. A tea without an entry breaks the product page, and a basket of 30 packets takes 3.1 seconds on the test warehouse. The direction is right.",
        ],
      ],
    ),
    release: file(
      shop,
      "Release 2.4",
      "Everything since 2.3 of 5 December. The owner sees the notes before they go out.",
      [
        [
          foreman,
          1,
          "23 pull requests since 2.3. 14 of them change something that people see. The migration took 52 seconds on a copy with 10,400 orders.",
        ],
      ],
    ),
    printing: file(
      notes,
      "Print the spring notebook",
      "Last spring's 150 copies were gone in April. This time 200, if the price holds.",
      [
        [
          foreman,
          2,
          "Hillside Print offers 200 copies of 96 pages for 1,240 euros. Last year it was 980 for 150. The offer ends on 10 January.",
        ],
        [you, 1, "Yes, take it. Same paper as last year."],
      ],
    ),
  };
}

const fact = (words: string, from: string, checked = true): Fact => ({ words, from, checked });
const turn = (who: string, daysAgo: number, text: string): Turn => ({
  who,
  at: Date.now() - daysAgo * DAY,
  text,
});

export const contexts = ({ islands, review, release, printing }: Tickets) =>
  ({
    reply: {
      summary:
        "Mika wants us to ship to the islands. This says no for this year, and leaves the issue open.",
      about: `The one carrier that goes there takes nine days, and green tea does not keep that long in a warm van. You decided in #${islands} to say no for this year, and why. New since then: eleven people would share one parcel a month. That solves the price, but not the nine days.`,
      promise: "To look at it again in September.",
      facts: [
        fact("takes nine days", `The carrier's written offer of 18 December, in #${islands}.`),
        fact("The only carrier", `heron asked three, in #${islands}. Two do not go there.`),
        fact(
          "after about five",
          "From our supplier's leaflet, for more than 25 degrees. We have not tried it.",
          false,
        ),
        fact("ends in September", `On 30 September, as the Foreman says in #${islands}.`),
      ],
      thread: [
        turn(
          "Mika Sund",
          24,
          "The checkout refuses my postcode. Could you ship to the islands too? I would order every month.",
        ),
        turn(
          "Tomas Reed",
          23,
          "That is on purpose, sorry: our carrier does not go there. I will find out who does.",
        ),
        turn(
          "Ana Brook",
          19,
          "Same here, on the north island. I would pay more for the post, if that is what it takes.",
        ),
        turn("Tomas Reed", 15, "We have asked three carriers and wait for their offers."),
        turn(
          "Mika Sund",
          4,
          "Any news? There are eleven of us now who would order together, so it could be one parcel a month. Fifteen euros for the post would be fine.",
        ),
      ],
    },
    review: {
      summary:
        "Tomas takes the stock from the warehouse, so that the product page tells the truth. This asks for two changes before it goes in.",
      about: `The page shows the shop's own count. In December it sold 14 packets that were not there, so #3 needs the number of the warehouse. Tomas offers that in 212 new lines over 6 files, his second pull request here.

**Has to change:** a tea without an entry breaks the page, and a basket asks the warehouse once for each packet.

**Smaller:** eight more, and three of those are questions.`,
      promise: "To look again on the day he pushes.",
      facts: [
        fact(
          "the whole page breaks",
          `kestrel opened such a tea and got an error page, in #${review}.`,
        ),
        fact("takes three seconds", "Measured on the test warehouse: 3.1 seconds for 30 packets."),
        fact("We said below five", "In #3: “Say *few left* below five packets.”"),
        fact(
          "shops that compete with us read these pages",
          "kestrel supposes so. Nobody here has said it, and no ticket does.",
          false,
        ),
      ],
      thread: [
        turn(
          "Tomas Reed",
          2,
          "**Take the stock from the warehouse**\n\nThe shop's count is only right after the evening's stocktaking. This asks the warehouse instead, and keeps the answers so that we do not ask all the time. `STOCK_FROM=shop` goes back to how it was.",
        ),
        turn(
          "Tomas Reed",
          0.3,
          "Ready for a look. I am not sure about the cache, and I did not know how to test what happens without an entry.",
        ),
      ],
    },
    release: {
      summary:
        "Tells everybody what is new in 2.4: baskets that stay, stock on the page, search by kind. Shops have to do three things before they upgrade.",
      about: `Everything since 2.3 of 5 December, from #${release}. 14 of 23 pull requests are in it. The other 9 change nothing that people see, such as tests and tidying.

**Shops have to act on three things:** run the migration, choose where the stock comes from, and empty the cache.

**Goes away:** the old address for guest baskets, in 2.6.`,
      promise: "That the old basket address answers until 2.6.",
      facts: [
        fact(
          "about a minute for ten thousand orders",
          `52 seconds for 10,400 orders, in #${release}.`,
        ),
        fact(
          "the shop can stay open",
          "Nobody has tried it while orders came in. The migration locks no table, so it should hold.",
          false,
        ),
        fact("a tenth of their size", "4 MB before and 380 KB now, over all 212 photos, in #7."),
        fact("until 2.6", "You decided it on 29 December, in #2."),
      ],
      thread: [],
    },
    mail: {
      summary:
        "Orders 200 spring notebooks from Hillside Print for 1,240 euros, and tells them where invoices go now.",
      about: `Last spring's 150 copies were gone in April, so you said yes to 200 in #${printing}. A copy costs 6.20 euros, 33 cents less than last year. Their offer ends on 10 January.`,
      promise: "To pay 1,240 euros, at the latest on 30 April.",
      facts: [
        fact("200 copies of 96 pages for 1,240 euros", "Ms Marsh's offer of 28 December."),
        fact("on the same paper as last year", `You said so in #${printing}.`),
        fact(
          "stops working at the end of January",
          "From the mail provider's notice. Nobody has looked whether others still write there.",
          false,
        ),
      ],
      thread: [
        turn(
          "You",
          7,
          "Dear Ms Marsh,\n\nwhat would 200 copies of the spring notebook cost this year? It has 96 pages again.",
        ),
        turn(
          "Ms Marsh, Hillside Print",
          5,
          "200 copies of 96 pages would be 1,240 euros, with delivery. Paper has become dearer, so I can only hold this until 10 January. We would print in the second week of February. Same paper as last time?",
        ),
      ],
    },
    photos: {
      summary:
        "Ana's photos took for ever on a phone. This says that they are a tenth of their size now.",
      about: "Live since this morning, from #7.",
      promise: null,
      facts: [],
      thread: [turn("Ana Brook", 12, "The photos take for ever on my phone.")],
    },
  }) satisfies Record<string, Context>;
