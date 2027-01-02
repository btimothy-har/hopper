import type { FileChange, Place } from "../../src/wire";
import { readSample, tidy } from "../prototype/walkthroughs";
import { make, REPO } from "./make-walkthrough";
import { expect, expectToFit, type Page, test } from "./stand";
import type { StandIn } from "./stand-in";
import { OPERATOR } from "./workspace";

// A browser that plays a screen with more pixels to a point sends a press in a closed-off frame to the wrong place.
test.use({ deviceScaleFactor: 1 });

const PICTURE =
  '<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><rect width="40" height="40"/></svg>';
const CODE: FileChange = {
  path: "src/steps.py",
  was: null,
  kind: "changed",
  added: 1,
  removed: 1,
  cut: null,
  parts: [{ now: 1, before: 1, lines: [" load()", "-sort()", "+sort(rows)", " save()"] }],
};
const PAGE = `<p data-place="The bill" style="height:60px">3 teas</p>
  <p data-place="The till"><button onclick="this.textContent = 'Paid'">Pay</button></p>`;

const DRAWN = {
  title: "Everything once",
  stops: [
    {
      title: "All kinds",
      words: "Look.",
      show: [
        tidy({ kind: "code", name: "Steps", file: "src/steps.py" }),
        tidy({ kind: "text", name: "Output", text: "one\ntwo\nthree\nfour" }),
        tidy({ kind: "table", name: "Runs", text: "day,ms\nMon,12\nTue,9\nWed,4" }),
        tidy({ kind: "chart", name: "Sales", text: "day,sold\nMon,12\nTue,9" }),
        tidy({ kind: "diagram", name: "Way", text: "flowchart TD\n  a[Load] --> b[Sort]" }),
        tidy({ kind: "pictures", name: "Cups", steps: [{ file: "full.svg", text: "Full" }] }),
        tidy({ kind: "page", name: "Shop", text: PAGE }),
        tidy({ kind: "link", name: "Preview", url: "http://localhost:4100/" }),
      ],
    },
    { title: "The end", words: "Done.", show: [] },
  ],
  files: [{ name: "full.svg", type: "image/svg+xml" as const, content: PICTURE }],
  changes: [CODE],
};

const thing = (page: Page, name: string) => page.getByRole("region", { name, exact: true });
const field = (page: Page) => page.getByRole("textbox", { name: /^Comment on / });
const places = (server: StandIn) =>
  server.workspace.walkthroughs.comments(REPO, 1).map(({ place }) => place);

async function writes(page: Page, text: string) {
  await field(page).fill(text);
  await page.getByRole("button", { name: "Save" }).click();
  await expect(field(page)).toHaveCount(0);
}
async function open(page: Page, server: StandIn, stop: 1 | 2 | "diff" = 1) {
  await page.goto(make(server, DRAWN)(stop));
  await expect(page.getByRole("heading", { level: 2 })).toBeVisible();
  // What comes in late pushes down what is to be pressed.
  if (stop === 1) await expect(page.locator(".diagram svg")).toBeVisible();
}

const inThing = (thing: number, words: string, number: number | null): Place => {
  const spot = { words, number };
  return { on: "thing", stop: 1, thing, version: 1, at: { first: spot, last: spot } };
};

/** Presses a place, and has the place that the comment is kept with. */
const PRESSED: [what: string, press: (page: Page) => Promise<void>, kept: Place][] = [
  [
    "a line of code",
    (page) => page.getByText("save()").click(),
    {
      on: "file",
      path: "src/steps.py",
      stop: 1,
      at: { first: { side: "now", number: 3 }, last: { side: "now", number: 3 } },
    },
  ],
  [
    "from a removed line to a new one",
    async (page) => {
      await page.getByText("sort(rows)").click();
      await page.getByRole("button", { name: "One more above" }).click();
    },
    {
      on: "file",
      path: "src/steps.py",
      stop: 1,
      at: { first: { side: "before", number: 2 }, last: { side: "now", number: 2 } },
    },
  ],
  [
    "several lines of output, from the last to the first",
    async (page) => {
      await page.getByText("three").click();
      await page.getByText("one", { exact: true }).click();
    },
    {
      on: "thing",
      stop: 1,
      thing: 2,
      version: 1,
      at: { first: { words: "one", number: 1 }, last: { words: "three", number: 3 } },
    },
  ],
  [
    "a row of a table",
    (page) => thing(page, "Runs").getByRole("cell", { name: "9" }).click(),
    inThing(3, "Tue", 2),
  ],
  [
    "a point of a chart",
    (page) => thing(page, "Sales").locator(".hit").nth(1).click(),
    inThing(4, "Tue", 2),
  ],
  [
    "a box of a diagram",
    (page) => thing(page, "Way").locator("svg").getByText("Sort").click(),
    inThing(5, "Sort", null),
  ],
  [
    "a picture",
    (page) => thing(page, "Cups").getByRole("img", { name: "Full" }).click(),
    inThing(6, "Full", 1),
  ],
  [
    "a part of an agent's page",
    (page) => page.frameLocator("iframe").getByText("3 teas").click(),
    inThing(7, "The bill", null),
  ],
  [
    "a whole thing",
    (page) => page.getByRole("button", { name: "Comment on Preview" }).click(),
    { on: "thing", stop: 1, thing: 8, version: 1, at: null },
  ],
  [
    "a stop",
    (page) => page.getByRole("button", { name: "Comment on stop 1" }).click(),
    { on: "stop", stop: 1 },
  ],
];
for (const [what, press, kept] of PRESSED) {
  test(`a press begins a comment on ${what}`, async ({ page, server }) => {
    await open(page, server);
    await press(page);
    await writes(page, "Why is it so?");
    await expect(page.getByRole("article", { name: "Comment 1" })).toContainText("Why is it so?");
    expect(places(server)).toEqual([kept]);
  });
}

/** From the button of a thing, by the keys alone. */
const KEYS: [what: string, go: (page: Page) => Promise<void>, kept: Place][] = [
  [
    "a line of code",
    async (page) => {
      await thing(page, "src/steps.py").getByRole("button", { name: "Comment on line 1" }).focus();
      for (const key of ["ArrowDown", "ArrowDown", "ArrowDown", "Enter"]) {
        await page.keyboard.press(key);
      }
    },
    PRESSED[0]?.[2] as Place,
  ],
  ...(
    [
      ["two lines of output", "Output", 2, ["two", "three"]],
      ["two rows of a table", "Runs", 3, ["Tue", "Wed"]],
    ] as const
  ).map(([what, name, thing, [first, last]]): (typeof KEYS)[number] => [
    what,
    async (page) => {
      await page.getByRole("button", { name: `Comment on ${name}` }).focus();
      for (const key of ["Tab", "ArrowDown", "Enter"]) await page.keyboard.press(key);
      await page.getByRole("button", { name: "One more below" }).focus();
      await page.keyboard.press("Enter");
      await field(page).focus();
    },
    {
      on: "thing",
      stop: 1,
      thing,
      version: 1,
      at: { first: { words: first, number: 2 }, last: { words: last, number: 3 } },
    },
  ]),
  [
    "a whole thing",
    async (page) => {
      await page.getByRole("button", { name: "Comment on Preview" }).focus();
      await page.keyboard.press("Enter");
    },
    { on: "thing", stop: 1, thing: 8, version: 1, at: null },
  ],
  ...(
    [
      ["a point of a chart", "Sales", "Tue", inThing(4, "Tue", 2)],
      ["a box of a diagram", "Way", "Sort", inThing(5, "Sort", null)],
      ["a picture", "Cups", "Full", inThing(6, "Full", 1)],
    ] as const
  ).map(([what, name, words, kept]): (typeof KEYS)[number] => [
    what,
    async (page) => {
      await page.getByRole("button", { name: `Comment on ${name}` }).focus();
      await page.keyboard.press("Enter");
      await page.getByRole("combobox", { name: "Where" }).selectOption(words);
      await field(page).focus();
    },
    kept,
  ]),
  [
    "a stop",
    async (page) => {
      await page.getByRole("button", { name: "Comment on stop 1" }).focus();
      await page.keyboard.press("Enter");
    },
    { on: "stop", stop: 1 },
  ],
];
for (const [what, go, kept] of KEYS) {
  test(`the keyboard alone comments on ${what}`, async ({ page, server }) => {
    await open(page, server);
    await go(page);
    if (test.info().project.name === "phone") await field(page).focus();
    await expect(field(page)).toBeFocused();
    await page.keyboard.type("By keys");
    await page.keyboard.press("ControlOrMeta+Enter");
    await expect(page.getByRole("article", { name: "Comment 1" })).toContainText("By keys");
    // One goes on from where one was.
    await expect(page.locator("button:focus")).toHaveAttribute("aria-label", /^Comment on /);
    expect(places(server)).toEqual([kept]);
  });
}

test("a control in an agent's page does what it is for, and begins no comment", async ({
  page,
  server,
}) => {
  await open(page, server);
  const shop = page.frameLocator("iframe");
  // A script cannot choose for the person.
  await shop.getByText("3 teas").evaluate((part: HTMLElement) => part.click());
  await shop.getByRole("button", { name: "Pay" }).click();
  await expect(shop.getByRole("button", { name: "Paid" })).toBeVisible();
  await expect(field(page)).toHaveCount(0);
});

test("a comment that is kept in one browser is in another, until it is removed there", async ({
  page,
  server,
  browser,
}) => {
  await open(page, server);
  const cookies = await page.context().cookies();
  const other = await (await browser.newContext({ baseURL: server.url })).newPage();
  await other.context().addCookies(cookies);
  await other.goto(page.url());
  await expect(other.getByRole("heading", { level: 2 })).toBeVisible();

  await page.getByText("three").click();
  await writes(page, "Too slow");
  const there = other.getByRole("article", { name: "Comment 1" });
  await expect(there).toContainText("Too slow");
  await expect(there).toContainText("Not sent");

  await there.getByRole("button", { name: "Edit comment 1" }).click();
  await other.getByRole("textbox", { name: "Change comment 1" }).fill("Far too slow");
  await other.getByRole("button", { name: "Save" }).click();
  await expect(page.getByRole("article", { name: "Comment 1" })).toContainText("Far too slow");

  await there.getByRole("button", { name: "Remove comment 1" }).click();
  await expect(there).toHaveCount(0);
  await expect(page.getByRole("article")).toHaveCount(0);
  await other.context().close();
});

test("words that were not kept are there again after turning to another stop", async ({
  page,
  server,
}) => {
  await open(page, server);
  await page.getByText("three").click();
  await field(page).fill("Half a th");
  await page.getByRole("link", { name: "Next" }).click();
  await expect(page.getByRole("heading", { level: 2 })).toHaveText("The end");
  await expect(field(page)).toHaveCount(0);
  await page.locator(".stops-foot").getByRole("link", { name: "Back" }).click();
  await expect(field(page)).toHaveValue("Half a th");
  await page.reload();
  await expect(field(page)).toHaveValue("Half a th");
  // They go along to another place, and are gone for good once they are dropped.
  await page.getByRole("button", { name: "Comment on Preview" }).click();
  await expect(field(page)).toHaveValue("Half a th");
  await page.getByRole("button", { name: "Cancel" }).click();
  await page.getByText("three").click();
  await expect(field(page)).toHaveValue("");
});

test("a comment whose answer got lost is kept once when it is tried again", async ({
  page,
  server,
}) => {
  await open(page, server);
  await page.getByText("three").click();
  await field(page).fill("Too slow");
  server.loseNextAnswer = true;
  await page.getByRole("button", { name: "Save" }).click();
  await expect(page.getByRole("alert")).toBeVisible();
  await expect(field(page)).toHaveValue("Too slow");
  await page.getByRole("button", { name: "Save" }).click();
  await expect(field(page)).toHaveCount(0);
  await expect(page.getByRole("article")).toHaveCount(1);
  expect(places(server)).toHaveLength(1);
});

test("all comments are sent in one go, and an answer stands at its comment as new until it was seen", async ({
  page,
  server,
}) => {
  await open(page, server);
  await page.getByRole("button", { name: "Comment on stop 1" }).click();
  await writes(page, "Nice");
  await page.getByText("three").click();
  await writes(page, "Why three?");
  await page.getByRole("button", { name: "Comments 2 not sent" }).click();
  await expectToFit(page, "the comments");
  const waiting = page.getByRole("region", { name: "Not sent" });
  await expect(waiting.getByRole("article")).toHaveCount(2);
  await page.getByRole("button", { name: "Send 2 comments" }).click();
  await expect(
    page.getByRole("region", { name: "Sent", exact: true }).getByRole("article"),
  ).toHaveCount(2);
  await expect(page.getByRole("button", { name: /^Send/ })).toHaveCount(0);
  await expect(page.getByRole("button", { name: /^(Edit|Remove)/ })).toHaveCount(0);

  await page.getByRole("button", { name: "Stops" }).click();
  await page.getByRole("link", { name: "Next" }).click();
  const { walkthroughs } = server.workspace;
  walkthroughs.say(REPO, 1, OPERATOR, { on: "comment", number: 2 }, "There were three runs.");
  // Whoever is elsewhere sees it at the ticket and in the list.
  await page.goto("/#/walkthroughs");
  await expect(
    page.locator(".walkthroughs").getByRole("link", { name: /1 new comments/ }),
  ).toBeVisible();
  await page.goto(`/#/tickets/1?worksite=${encodeURIComponent(REPO)}`);
  await expect(page.locator(".walkthrough-list")).toContainText("1 new comments");
  await page.getByRole("link", { name: "W1 Everything once" }).click();
  await page.getByRole("button", { name: "Comments 1 new" }).click();
  await page.getByRole("link", { name: /"Output"/ }).click();

  const asked = page.getByRole("article", { name: "Comment 2" });
  await expect(asked).toBeInViewport();
  await expect(asked.locator(".said")).toHaveText([/Why three\?/, /New.*There were three runs\./]);
  // It stands under the line that it is about.
  await expect(page.locator(".line.commented + .comment")).toContainText("There were three runs.");
  await expect(asked.getByText("New", { exact: true })).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Comments", exact: true })).toBeVisible();

  await asked.getByRole("button", { name: "Answer comment 2" }).click();
  await page.getByRole("textbox", { name: "Answer comment 2" }).fill("Thanks");
  await page.getByRole("button", { name: "Save" }).click();
  await expect(asked.locator(".said").last()).toContainText("Thanks");
  expect(places(server).at(-1)).toEqual({ on: "comment", number: 2 });
});

test("a new answer that was not on the screen stays new, whatever was seen after it", async ({
  page,
  server,
}) => {
  await open(page, server, 2);
  const { walkthroughs } = server.workspace;
  walkthroughs.say(REPO, 1, OPERATOR, { on: "stop", stop: 1 }, "First");
  walkthroughs.say(REPO, 1, OPERATOR, { on: "stop", stop: 2 }, "Second");
  const second = page.getByRole("article", { name: "Comment 2" });
  await expect(second).toContainText("New");
  await expect(second).not.toContainText("New");
  await expect(page.getByRole("button", { name: "Comments 2 new" })).toBeVisible();
  await page.locator(".stops-foot").getByRole("link", { name: "Back" }).click();
  await expect(page.getByRole("button", { name: "Comments", exact: true })).toBeVisible();
});

test("a new answer further down than the screen stays new until one goes there", async ({
  page,
  server,
}) => {
  await open(page, server);
  const { walkthroughs } = server.workspace;
  const below: Place = { on: "thing", stop: 1, thing: 8, version: 1, at: null };
  walkthroughs.say(REPO, 1, OPERATOR, below, "Below");
  const first = page.getByRole("article", { name: "Comment 1" });
  await expect(first).toContainText("New");
  // It was there before the second one, so that it would be read before it too.
  walkthroughs.say(REPO, 1, OPERATOR, { on: "stop", stop: 1 }, "In sight");
  const second = page.getByRole("article", { name: "Comment 2" });
  await expect(second).toContainText("New");
  await expect(second).not.toContainText("New");
  await expect(first).not.toBeInViewport();
  await expect(first).toContainText("New");
  await first.scrollIntoViewIfNeeded();
  await expect(first).not.toContainText("New");
  await expect(page.getByRole("button", { name: "Comments", exact: true })).toBeVisible();
});

test("a comment on code is in the stop and in the diff, also on a line far from the change", async ({
  page,
  server,
}) => {
  const rest = Array.from({ length: 30 }, (_, index) => ` step(${index})`);
  const long = {
    ...CODE,
    parts: [{ now: 1, before: 1, lines: [...(CODE.parts[0]?.lines ?? []), ...rest] }],
  };
  const show = [tidy({ kind: "code", name: "Steps", file: CODE.path, lines: "20-24" })];
  const stops = [{ title: "Far", words: "", show }];
  await page.goto(make(server, { title: "Long", stops, changes: [long] })(1));
  await page.getByText("step(18)").click();
  await writes(page, "And then?");
  await page.goto("about:blank");
  await page.goto(`/#/walkthroughs/1/diff?worksite=${encodeURIComponent(REPO)}`);
  await expect(page.locator(".line.commented + .comment")).toContainText("And then?");
});

test("a comment on another version brings that version up", async ({ page, server }) => {
  const versions = [
    { name: "Before", text: "slow" },
    { name: "Now", text: "fast" },
  ];
  const show = [tidy({ kind: "text", name: "Time", versions })];
  await page.goto(make(server, { title: "Two", stops: [{ title: "One", words: "", show }] })(1));
  const spot = { words: "slow", number: 1 };
  const place = { on: "thing", stop: 1, thing: 1, version: 1, at: { first: spot, last: spot } };
  server.workspace.walkthroughs.say(REPO, 1, OPERATOR, place as Place, "It was this");
  await page.getByRole("button", { name: "Comments 1 new" }).click();
  await page.getByRole("link", { name: /"Time"/ }).click();
  await expect(page.getByRole("button", { name: /^Before/ })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  await expect(page.getByRole("article", { name: "Comment 1" })).toBeInViewport();
});

test("the samples take comments at every place without being wider than the screen", async ({
  page,
  server,
}) => {
  const sample = readSample("sales-pipeline");
  await page.goto(make(server, sample)(1));
  await page.locator(".place-button, .hit").first().click({ force: true });
  await expect(field(page)).toBeVisible();
  await expectToFit(page, "a comment in a sample");
  // What a stop shows scrolls in its own place. The app itself has nothing to scroll, either way.
  const past = () => {
    const { scrollWidth, scrollHeight } = document.documentElement;
    return [scrollWidth - innerWidth, scrollHeight - innerHeight];
  };
  for (const place of [".place-button, .hit", ".stop-things .comment-button"]) {
    await page.locator(place).last().click({ force: true });
    expect(await page.evaluate(past)).toEqual([0, 0]);
  }
});

test("output keeps its lines whole and scrolls in its frame, with numbers, letters and comments in sight", async ({
  page,
  server,
}) => {
  await page.setViewportSize({ width: 360, height: 700 });
  const row = (name: string) => `${name.padEnd(60)}12 ms   passed`;
  const text = [row("load"), row("sort"), "short"].join("\n");
  const show = [tidy({ kind: "text", name: "Runs", text, points: { A: "sort" } })];
  await page.goto(
    make(server, { title: "Out", stops: [{ title: "Out", words: "**A** it", show }] })(1),
  );
  const lines = page.locator(".lines");
  const line = lines.locator(".line").nth(1);
  const short = lines.locator(".line").nth(2);
  await expect(line).toBeVisible();
  // One line high, as the short one is.
  const high = async (row: typeof line) => (await row.locator("code").boundingBox())?.height;
  // The letter is a little higher than a line.
  expect(((await high(line)) ?? 0) / ((await high(short)) ?? 1)).toBeLessThan(1.2);
  await expectToFit(page, "the output");

  await line.getByText("sort").click();
  await writes(page, "Is it slow?");
  await lines.evaluate((frame) => frame.scrollTo({ left: frame.scrollWidth }));
  const inFrame = async (part: string) => {
    const [all, one] = [await lines.boundingBox(), await lines.locator(part).boundingBox()];
    if (!all || !one) throw new Error(`${part} is not drawn`);
    return one.x >= all.x - 0.5 && one.x + one.width <= all.x + all.width + 0.5;
  };
  for (const part of [".lettered .line-number", ".lettered .letter", ".comment"]) {
    expect(await inFrame(part), part).toBe(true);
  }
  expect(await lines.evaluate((frame) => frame.scrollLeft)).toBeGreaterThan(50);
});
