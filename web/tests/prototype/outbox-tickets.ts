import type { Person } from "../../src/wire";
import type { Workspace } from "../browser/workspace";

// The tickets that the texts of the outbox come from, with what was said in them.

const DAY = 24 * 60 * 60_000;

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
