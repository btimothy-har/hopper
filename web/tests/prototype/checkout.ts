import type { Person, Post, SummaryPoint } from "../../src/wire";
import type { Workspace } from "../browser/workspace";

/** `[days before the newest day, time, who, text]` */
type Said = [number, string, "you" | "foreman", string];

/** Three days in one channel, with enough said for a summary. */
const STORY: Said[] = [
  [
    2,
    "09:12",
    "you",
    "New subject for this channel: guests should be able to buy without an account, and we move card payments to the new provider. Both before the spring sale.",
  ],
  [
    2,
    "09:14",
    "foreman",
    "Understood. Before I file anything, two things decide how big this is:\n\n1. Does a guest get an account at all, or never?\n2. Which ways to pay have to work on the first day?",
  ],
  [
    2,
    "09:31",
    "you",
    "1: no account needed to order. Offer one after they have paid, never before.",
  ],
  [2, "09:32", "you", "2: cards and bank transfer. Wallets can wait until after the sale."],
  [
    2,
    "09:36",
    "foreman",
    "Good. I filed four tickets:\n\n- #13 Order without an account\n- #14 Card payments through the new provider\n- #15 Address form that works on a phone\n- #16 Receipts by email\n\n**finch** takes #13 and **plover** takes #14. #15 and #16 wait, because both need the order to exist first.",
  ],
  [
    2,
    "11:48",
    "foreman",
    "plover asks how long we hold stock once somebody starts to pay. Without a hold, two people can buy the last packet. I would hold it for 30 minutes.",
  ],
  [2, "11:55", "you", "Hold it, yes. 30 is fine."],
  [
    2,
    "14:02",
    "foreman",
    "finch's plan for #13 passed its check. One point for you: an order without an account needs an email address, so the order table gets a new column that old orders leave empty. Nothing about old orders changes.",
  ],
  [2, "14:20", "you", "Fine."],
  [
    2,
    "17:40",
    "foreman",
    "End of day: finch has the guest order working up to the payment step. plover has the provider's test payments going through. Nothing is merged yet.",
  ],
  [
    1,
    "08:50",
    "you",
    "I slept on the stock hold. 30 minutes is too long for the small batches. Make it 15.",
  ],
  [
    1,
    "08:52",
    "foreman",
    "15 it is. plover has it in #14, and I changed the ticket's text so that the Checker tests 15.",
  ],
  [
    1,
    "10:05",
    "foreman",
    "What happens when a card is declined is not written anywhere. I propose: keep the basket, say what went wrong in plain words, and let them try again twice before we suggest bank transfer.",
  ],
  [1, "10:11", "you", "Yes, like that. And never lose the basket, whatever happens."],
  [1, "10:12", "foreman", "Noted as a rule for both Jobs."],
  [1, "11:30", "you", "The address form on the phone is painful. Seven fields."],
  [
    1,
    "11:38",
    "foreman",
    "I can cut it to four: name in one field, street, postcode, town. The postcode lookup I had in mind costs money per call. Do you want it?",
  ],
  [1, "11:45", "you", "No lookup. Four fields."],
  [1, "11:47", "foreman", "**tern** takes #15 with that."],
  [1, "13:15", "you", "Do vouchers work for guests?"],
  [
    1,
    "13:22",
    "foreman",
    "Not as #13 is written. Adding them is about a day more and touches the payment step that plover is in. I would leave vouchers out of the first version and do them after the sale.",
  ],
  [1, "13:25", "you", "Leave them out."],
  [
    1,
    "15:58",
    "foreman",
    "#16 needs a sender address for receipts, for example `orders@` or `shop@` on your domain. The provider has to verify it, which can take a day or two. Which one should it be?",
  ],
  [
    1,
    "18:10",
    "foreman",
    "Status before you go:\n\n- **finch** (#13): guest order works end to end on a test payment, under its last check\n- **plover** (#14): declined cards handled, one test still fails\n- **tern** (#15): four fields, under check\n- **#16**: waits for the sender address",
  ],
  [1, "18:22", "you", "Good. Leave it there for tonight, I'll read up tomorrow."],
  [
    0,
    "08:30",
    "foreman",
    "tern's address form passed its check and is merged. I tried it at phone width: four fields, no sideways scrolling.",
  ],
  [
    0,
    "09:47",
    "foreman",
    "The Checker found a real problem in plover's work: pressing **Pay** twice on a slow line could charge the card twice. plover has a fix (one payment per order, whatever the button does) and it is being checked now.",
  ],
  [
    0,
    "11:20",
    "foreman",
    "finch's guest order passed. It is ready in pull request 41. It changes the order table, so I would rather merge it while you can watch the first orders. Today, or tomorrow morning?",
  ],
  [
    0,
    "11:22",
    "foreman",
    "One more for you: the sale page promises free shipping but no amount is written anywhere. I would take 40, which covers about two orders in three from last spring. What should it be?",
  ],
  [
    0,
    "12:40",
    "foreman",
    "I asked plover to keep the old checkout behind a switch for a week after launch, so that we can turn back without a release. Say if you would rather not.",
  ],
  [
    0,
    "14:05",
    "foreman",
    "plover's double-charge fix passed. **lark** starts on the order confirmation page, #17, which the guest order now makes possible.",
  ],
  [
    0,
    "14:12",
    "foreman",
    "lark asks whether the confirmation page shows the delivery day. We have no reliable day to show yet, so I told lark to leave it out.",
  ],
];

/** What a point says, and what the post behind it contains. */
type Rests = [text: string, on: string];

const WAITING: Rests[] = [
  ["Which sender address for receipts? #16 cannot start without it.", "#16 needs a sender address"],
  [
    "Merge the guest order (pull request 41) today, or tomorrow morning?",
    "finch's guest order passed",
  ],
  ["Free shipping from what amount? The Foreman would take 40.", "One more for you"],
];
const RECAP: Rests[] = [
  ["The address form with four fields is merged.", "tern's address form passed"],
  ["The guest order passed its check, in pull request 41.", "finch's guest order passed"],
  [
    "The old checkout stays behind a switch for a week after launch, unless you object.",
    "I asked plover to keep the old checkout",
  ],
  [
    "Pressing Pay twice could charge a card twice. That is fixed and passed its check.",
    "plover's double-charge fix passed",
  ],
];
const DECIDED: Rests[] = [
  ["No vouchers for guests in the first version.", "Leave them out."],
  ["The address form has four fields and no paid postcode lookup.", "No lookup. Four fields."],
  ["A declined card keeps the basket: two more tries, then bank transfer.", "Yes, like that."],
  ["Stock is held for 15 minutes once somebody starts to pay.", "I slept on the stock hold"],
  ["Cards and bank transfer at launch. Wallets wait until after the sale.", "2: cards and bank"],
  ["No account is needed to order. One is offered after payment.", "1: no account needed"],
];

/** What the story's tickets are called, from #13 on. */
export const CHECKOUT_TICKETS = [
  "Order without an account",
  "Card payments through the new provider",
  "Address form that works on a phone",
  "Receipts by email",
  "Order confirmation page",
];

/** The one channel with a summary. The newest post came after it. */
export function tellOfCheckout(workspace: Workspace, worksite: string, foreman: Person): void {
  const channel = workspace.addChannel(worksite, "checkout");
  const newest = new Date();
  // The last word was said at 14:12, which must not lie ahead.
  if (newest.getHours() < 15) newest.setDate(newest.getDate() - 1);
  const said: Post[] = [];
  const say = ([ago, time, who, text]: Said) => {
    const post = workspace.post(channel, text, who === "you" ? { kind: "human" } : foreman);
    const [hours = 0, minutes = 0] = time.split(":").map(Number);
    const at = new Date(newest);
    at.setDate(at.getDate() - ago);
    post.at = at.setHours(hours, minutes, 0, 0);
    // Seen long ago, so that nobody who plays the Foreman answers it.
    post.receipts = post.receipts.map(({ agent }) => ({ agent, progress: "taken", at: post.at }));
    said.push(post);
  };
  const points = (rests: Rests[]): SummaryPoint[] =>
    rests.map(([text, on]) => {
      const post = said.find((one) => one.text.includes(on));
      if (!post) throw new Error(`no post says "${on}"`);
      return { text, post: post.id };
    });

  STORY.slice(0, -1).forEach(say);
  const parts = {
    context: "Guest checkout and new card payments, both live before the spring sale.",
    waiting: points(WAITING),
    recap: points(RECAP),
    decided: points(DECIDED),
  };
  workspace.summarise(channel, parts, (said.at(-1)?.at ?? 0) + 3 * 60_000);
  STORY.slice(-1).forEach(say);
  // The person has read up to the evening before.
  const conversation = workspace.conversations.find(({ id }) => id === channel);
  const evening = said.findLast((post) => post.author.kind === "human");
  if (conversation && evening) conversation.read_through = evening.id;
}
