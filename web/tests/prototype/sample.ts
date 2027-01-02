import type { AgentId, JobLevel, LabelColour, ModelsOffered, Person } from "../../src/wire";
import type { Workspace } from "../browser/workspace";
import { CHECKOUT_TICKETS, tellOfCheckout } from "./checkout";
import { fillOutbox } from "./outbox";
import { readSample, sampleNames } from "./walkthroughs";

const MINUTE = 60_000;
const COLOURS: Record<string, LabelColour> = {
  basket: "blue",
  bug: "red",
  mail: "yellow",
  product: "green",
};
const HUMAN: Person = { kind: "human" };
const SHOP = "/work/tea-shop";
const NOTES = "/work/field-notes";
const EXAMPLES = "/work/examples";

const operator = (n: number, name: string): Person => ({
  kind: "operator",
  agent_id: `ag_${n}`,
  floor_id: "fl_1",
  job: { id: `jb_${n}`, name },
});
const FOREMAN: Person = { kind: "foreman", agent_id: "ag_1", floor_id: "fl_1" };
const KESTREL = operator(2, "kestrel");
const HERON = operator(3, "heron");
const SWIFT = operator(4, "swift");
const WREN = operator(5, "wren");

const offers: ModelsOffered = {
  models: [
    { name: "maker/large", label: "Large", group: "maker", efforts: ["low", "medium", "high"] },
    { name: "maker/small", label: "Small", group: "maker", efforts: ["low", "medium"] },
    { name: "other/quick", label: "Quick", group: "other", efforts: [] },
  ],
  models_problem: null,
  efforts: ["low", "medium", "high"],
  subagent_model: true,
  subagent_effort: true,
};

/** A working day in two worksites, with something in every state that a page can show. */
export function fill(workspace: Workspace): void {
  workspace.engines = [
    { name: "first", version: "19.8", problem: null, offers },
    {
      name: "second",
      version: null,
      problem: "second is signed out. Sign in on this machine.",
      offers: { ...offers, subagent_effort: false },
    },
  ];
  workspace.addWorksite(SHOP, "Tea shop");
  workspace.addWorksite(NOTES, "Field notes");
  const general = workspace.conversations.find((one) => one.worksite === SHOP)?.id ?? 1;
  workspace.addChannel(SHOP, "mornings");
  workspace.addRoutine(SHOP, "Morning look", {
    words: "Look at the open pull requests, the board and anything that got stuck.",
    channel: "mornings",
    zone: Intl.DateTimeFormat().resolvedOptions().timeZone,
    last_run_at: new Date().setHours(8, 0, 4, 0),
  });
  workspace.addRoutine(SHOP, "Week's end", {
    words: "Say what was merged this week.",
    days: ["friday"],
    time: "16:30",
    next_at: null,
  });
  const agents: [Person, JobLevel][] = [
    [FOREMAN, "default"],
    [KESTREL, "high"],
    [HERON, "default"],
    [SWIFT, "low"],
    [WREN, "default"],
  ];
  const lines = agents.map(([person, level]) => workspace.addAgent(SHOP, person, level));

  const file = (title: string, body: string, labels: string[] = [], parent?: number) =>
    workspace.file({ worksite: SHOP, title, body, labels, parent: parent ?? null }, FOREMAN).number;
  const basket = file(
    "Rework the basket",
    "People lose their basket when they sign in halfway.\n\nThis covers the basket, stock and prices.",
    ["basket"],
  );
  const merge = file(
    "Keep the basket when somebody signs in",
    "Merge the guest basket into the account's own.\n\n- Same tea twice: add the amounts\n- Out of stock: keep it and **say so**\n\n```ts\nmergeBaskets(guest, account)\n```",
    ["basket", "bug"],
    basket,
  );
  const stock = file(
    "Show stock on the product page",
    "Say *few left* below five packets.",
    ["product"],
    basket,
  );
  const prices = file("Round prices the same way everywhere", "0.5 rounds up.", ["bug"], basket);
  const search = file("Search by kind of tea", "Green, black, oolong and herbal.", ["product"]);
  const mail = file("Send a receipt by email", "It needs the sender's address first.", ["mail"]);
  const photos = file("Smaller photos on phones", "They are 4 MB each today.", ["product"]);
  file("Gift cards", "An idea for later. Nobody has thought it through.");
  file("Dark theme for the shop", "Several people asked for it.", ["product"]);
  const slow = file("The checkout is slow on Fridays", "It takes nine seconds.", ["bug", "basket"]);
  const sizes = file("Sell tea in larger packets", "250 g and 500 g.", ["product"]);
  const terms = file("Send news once a month", "Only to people who said yes.", ["mail"]);
  for (const title of CHECKOUT_TICKETS) file(title, "It comes from #checkout.");

  for (const { labels } of workspace.tickets) {
    for (const label of labels) label.colour = COLOURS[label.name] ?? "cyan";
  }

  const act = workspace.act.bind(workspace);
  for (const number of [terms, sizes, slow, merge, stock, prices, search, mail, photos]) {
    act(SHOP, number, { action: "promote" });
  }
  act(SHOP, merge, { action: "claim" }, KESTREL);
  act(SHOP, stock, { action: "claim" }, HERON);
  act(SHOP, mail, { action: "claim" }, SWIFT);
  act(SHOP, mail, { action: "block", text: "Which address should receipts come from?" }, SWIFT);
  act(SHOP, prices, { action: "claim" }, WREN);
  // Kestrel's second step is under its second check.
  const run = (number: number, ago: number, took: number | null) => {
    const started_at = Date.now() - ago * 60_000;
    const ended_at = took === null ? null : started_at + took * 60_000;
    return { number, used: [], started_at, ended_at, limit_ms: 3_600_000 };
  };
  const step = {
    kind: "build",
    criteria: ["It works"],
    looks: 0,
    look_due: true,
    items: [],
    result: null,
  } as const;
  workspace.keepBlueprint({
    id: 1,
    worksite: SHOP,
    operator: KESTREL,
    goals: ["The basket stays when somebody signs in"],
    tickets: [merge],
    stage: "checking",
    check: 3,
    count: 3,
    steps: [
      {
        ...step,
        criteria: [...step.criteria],
        items: [],
        goal: "Merge the two baskets",
        ended: { how: "passed" },
        checks: [run(1, 140, 12)],
      },
      {
        ...step,
        criteria: [...step.criteria],
        items: [],
        goal: "Say what was merged",
        ended: null,
        checks: [run(2, 95, 60), run(3, 4.5, null)],
      },
    ],
    created_at: Date.now() - 200 * 60_000,
    updated_at: Date.now(),
  });
  const pull = "https://github.com/example/tea-shop/pull/41";
  act(SHOP, prices, { action: "finish", text: "Merged, with the tests green.", pull }, WREN);
  const photoDone = {
    action: "close",
    reason: "merged",
    text: "Live since this morning.",
  } as const;
  act(SHOP, photos, photoDone, FOREMAN);

  const lineOf = (number: number) =>
    workspace.tickets.find((one) => one.worksite === SHOP && one.number === number)
      ?.conversation_id ?? 0;
  const say = (line: number, text: string, author: Person = HUMAN) =>
    workspace.post(line, text, author);
  const taken = (line: number, text: string, agent: Person, answer?: string) =>
    workspace.take(line, say(line, text).id, agent, answer);

  taken(
    general,
    "Morning! What is the plan for today?",
    FOREMAN,
    "Three Jobs are out:\n\n1. **kestrel** keeps the basket when somebody signs in\n2. **heron** shows stock on the product page\n3. **swift** sends receipts by email\n\nPrices are done and photos are live.",
  );
  taken(
    general,
    "How will kestrel do the basket?",
    FOREMAN,
    "This is the plan for #2:\n\n1. Find out where the basket is lost\n2. Merge both baskets, and add the amounts of the same tea\n3. Say what is out of stock\n\nThe first one is done.",
  );
  taken(general, "Can search wait until next week?", FOREMAN, "Yes. I moved it below the basket.");
  say(general, "heron has the stock numbers working. The wording is next.", FOREMAN);
  taken(general, "One more thing: no deploys after four today.", FOREMAN);
  say(
    general,
    "kestrel wants to leave vouchers out of #2, because the ticket does not name them. Is that fine?",
    FOREMAN,
  );

  const design = workspace.addChannel(SHOP, "design");
  taken(
    design,
    "The green on the buttons is too loud.",
    FOREMAN,
    "Agreed. heron can tone it down while the product page is open anyway. I will put it on #3.",
  );
  taken(design, "And make the dark theme follow the system.", FOREMAN, "Noted on #9.");
  const releases = workspace.addChannel(SHOP, "releases");
  say(
    releases,
    "Photos went live this morning. Prices are next, once you have looked at #4.",
    FOREMAN,
  );
  const suppliers = workspace.addChannel(SHOP, "suppliers");
  say(suppliers, "Which address may the shop send receipts from? #6 waits for it.", FOREMAN);
  const ideas = workspace.addChannel(NOTES, "ideas");
  say(ideas, "Sketches next to the text, like in a paper notebook.");

  say(lineOf(merge), "What happens when both baskets have the same tea?", FOREMAN);
  say(
    lineOf(merge),
    "The amounts are added, up to what is in stock. `mergeBaskets` has a test for it.",
    KESTREL,
  );
  say(lineOf(merge), "I need the stock count for that. Where does it come from?", KESTREL);
  say(lineOf(merge), "From `stockOf(tea)`. It is on my branch and merges today.", HERON);
  say(lineOf(merge), "Good. Wait for that merge, then finish.", FOREMAN);
  say(lineOf(stock), "I use the count from the warehouse, not the one in the shop.", HERON);
  taken(
    lines[1] ?? 0,
    "How is it going?",
    KESTREL,
    "The merge works. The Checker found one thing.",
  );
  say(lineOf(mail), "Which address should receipts come from?", SWIFT);

  show(workspace);
  sessions(workspace);
  spread(workspace);
  tellOfCheckout(workspace, SHOP, FOREMAN);
  fillOutbox(workspace);
}

/** In the shop more than are shown at once, and one of every other kind of work in a worksite of their own. */
function show(workspace: Workspace): void {
  workspace.addWorksite(EXAMPLES, "Examples");
  const DAY = 24 * 60 * MINUTE;
  const earlier = [
    "The basket is still there after signing in",
    "Receipts come from the shop's own address",
    "Search finds a tea by its harvest",
    "The warehouse count wins over the shop's",
    "A gift card can pay for a part",
  ];
  const { stops, ...rest } = readSample("hold-stock");
  for (const [index, title] of earlier.entries()) {
    const at = Date.now() - (earlier.length + 1 - index) * DAY - index * 47 * MINUTE;
    const made = { ...rest, title, stops: stops.slice(0, 1), at };
    workspace.walkthroughs.add(SHOP, index + 1, KESTREL, made);
  }
  const place = { on: "stop", stop: 1 } as const;
  workspace.walkthroughs.say(SHOP, 2, KESTREL, place, "I left the old address in for a week.");
  for (const name of sampleNames()) {
    const made = readSample(name);
    const body = "Something to walk through.";
    const [worksite, ticket] =
      name === "hold-stock"
        ? [SHOP, 14]
        : [EXAMPLES, workspace.file({ worksite: EXAMPLES, title: made.title, body }).number];
    if (name === "hold-stock") {
      // Before the change was finished there was a shorter one.
      const title = "Hold the stock: a first look";
      workspace.walkthroughs.add(worksite, ticket, KESTREL, {
        ...made,
        title,
        stops: made.stops.slice(0, 2),
        at: Date.now() - DAY,
      });
    }
    workspace.walkthroughs.add(worksite, ticket, KESTREL, made);
  }
}

function sessions(workspace: Workspace): void {
  const at = Date.now() - 9 * MINUTE;
  workspace.agent("ag_2").transcript.push(
    { kind: "told", at, text: "Work on ticket #2: Keep the basket when somebody signs in." },
    { kind: "thought", at, text: "The basket hangs on the session. Look there first." },
    { kind: "said", at, text: "I will look at how the session changes at **sign-in**." },
    {
      kind: "called",
      at,
      call: "c1",
      tool: "read",
      arguments: { path: "src/basket/session.ts" },
    },
    {
      kind: "returned",
      at,
      call: "c1",
      text: "export function startSession() {…}",
      failed: false,
    },
    { kind: "called", at, call: "c2", tool: "shell", arguments: { command: "pnpm test basket" } },
    { kind: "returned", at, call: "c2", text: "1 failed, 14 passed", failed: true },
    { kind: "said", at, text: "One test fails, as it should: it shows the lost basket." },
  );
  workspace.agent("ag_4").screen =
    "Allow this command?\n\n  curl https://mail.example.com\n\n> Yes\n  No";
  const id: AgentId = "ag_1";
  workspace.note(id, "No deploys after four.", { standing_rule: true, evidence: "No deploys…" });
  workspace.note(id, "The warehouse count is the right one.");
  workspace.note(id, "Search comes first.", {
    struck_at: Date.now(),
    struck_reason: "It can wait until next week.",
  });
  workspace.setState("ag_1", { state: "idle" });
  workspace.setState("ag_2", { state: "working" });
  workspace.setState("ag_3", { state: "working" });
  workspace.setState("ag_4", {
    state: "blocked",
    on: "permission",
    line: "Allow this command? curl https://mail.example.com",
  });
  workspace.setState("ag_5", { state: "ended", why: "its program was stopped", again: null });
}

/** Everything was made just now. This puts it over the last hours, in the order it happened. */
function spread(workspace: Workspace): void {
  const posts = workspace.conversations.flatMap((one) => one.posts).sort((a, b) => a.id - b.id);
  const now = Date.now();
  posts.forEach((post, index) => {
    post.at = now - (posts.length - index) * 7 * MINUTE;
  });
  for (const ticket of workspace.tickets) {
    ticket.created_at = now - 26 * 60 * MINUTE;
    ticket.updated_at = now - ticket.number * 11 * MINUTE;
    if (ticket.held_since) ticket.held_since = now - 95 * MINUTE;
  }
  for (const [index, { agent }] of workspace.agents.entries()) {
    agent.since = now - (index + 1) * 6 * MINUTE;
  }
  for (const one of workspace.conversations) {
    // The newest answer is still unread in some of them.
    one.read_through = one.id % 2 ? (one.posts.at(-2)?.id ?? 0) : (one.posts.at(-1)?.id ?? 0);
  }
}
