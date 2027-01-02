import { createSocket } from "node:dgram";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import type { Locator } from "@playwright/test";
import type { FileChange, Stop } from "../../src/wire";
import { readSample, sampleNames, tidy } from "../prototype/walkthroughs";
import { make } from "./make-walkthrough";
import { expect, type Page, test } from "./stand";
import type { StandIn } from "./stand-in";

const stopOf = (show: unknown[], words = "(A) Here."): Stop => ({
  title: "A stop",
  words,
  show: show.map(tidy),
});

async function draw(page: Page, server: StandIn, stop: Stop, changes: FileChange[] = []) {
  await page.goto(make(server, { title: stop.title, stops: [stop], changes })(1));
  await expect(page.getByRole("heading", { level: 2 })).toHaveText(stop.title);
}

/** What the browser complained of. */
function complaints(page: Page): string[] {
  const said: string[] = [];
  page.on("console", (message) => message.type() === "error" && said.push(message.text()));
  page.on("pageerror", (error) => said.push(error.message));
  return said;
}

const thing = (page: Page, name: string) => page.getByRole("region", { name });
const letter = (page: Page, name: string, which = "A") =>
  thing(page, name).getByRole("img", { name: new RegExp(`^Letter ${which}`) });

for (const name of sampleNames()) {
  test(`every stop of the sample ${name} is drawn`, async ({ page, server }) => {
    const sample = readSample(name);
    const at = make(server, sample);
    const said = complaints(page);
    for (const [index, stop] of sample.stops.entries()) {
      await page.goto(at(index + 1));
      await expect(page.getByRole("heading", { level: 2 })).toHaveText(stop.title);
      await expect(page.locator(".thing, .code-file")).toHaveCount(stop.show.length);
      // Each letter in the words has found its place, so that it can be pressed.
      const letters = [...new Set(stop.words.match(/\([A-Z]\)/g) ?? [])];
      await expect(page.locator(".stop-words button.letter")).toHaveCount(letters.length);
      for (const kind of ["chart", "diagram", "table"] as const) {
        const many = stop.show.filter((one) => one.kind === kind).length;
        const drawn = { chart: "svg.chart", diagram: ".diagram svg", table: ".thing-table" }[kind];
        await expect(page.locator(drawn)).toHaveCount(many);
      }
      const isWider = () => document.documentElement.scrollWidth > innerWidth;
      expect(await page.evaluate(isWider)).toBe(false);
    }
    expect(said).toEqual([]);
  });
}

const PICTURE = (colour: string) =>
  `<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><rect width="40" height="40" fill="${colour}"/></svg>`;
const wholeFile = (path: string, lines: string[]): FileChange => ({
  path,
  was: null,
  kind: "changed",
  added: 1,
  removed: 0,
  cut: null,
  parts: [{ now: 1, before: 1, lines }],
});

/** Of every kind what it was and what it is now, and what is seen of each. `A` stands at a place of the second. */
const KINDS: {
  kind: string;
  was: object;
  now: object;
  sees: (shown: Locator) => [was: Locator, now: Locator];
  /** Where a letter leads to, if not to the letter itself. */
  leads?: string;
  /** A link has no places. */
  at?: string;
}[] = [
  {
    kind: "code",
    was: { file: "src/old.py" },
    now: { file: "src/new.py" },
    sees: (shown) => [
      shown.locator(".line.added", { hasText: "take_one()" }),
      shown.locator(".line.added", { hasText: "take_two()" }),
    ],
    at: "take_two()",
  },
  {
    kind: "text",
    was: { text: "took one" },
    now: { text: "took two" },
    sees: (shown) => [shown.getByText("took one"), shown.getByText("took two")],
    at: "took two",
  },
  {
    kind: "table",
    was: { text: "day,sold\nMon,1" },
    now: { text: "day,sold\nTue,2" },
    sees: (shown) => [
      shown.getByRole("row", { name: "Mon 1" }),
      shown.getByRole("row", { name: "Tue" }),
    ],
    at: "Tue",
  },
  {
    kind: "chart",
    was: { text: "day,sold\nMon,1" },
    now: { text: "day,sold\nTue,2" },
    sees: (shown) => [
      shown.locator("svg.chart").getByText("Mon"),
      shown.locator("svg.chart").getByText("Tue"),
    ],
    at: "Tue",
  },
  {
    kind: "diagram",
    was: { text: "flowchart TD\n  a[Load]" },
    now: { text: "flowchart TD\n  a[Sort]" },
    sees: (shown) => [
      shown.locator(".diagram svg").getByText("Load"),
      shown.locator(".diagram svg").getByText("Sort"),
    ],
    at: "Sort",
  },
  {
    kind: "pictures",
    was: { steps: [{ file: "was.svg", text: "Full" }] },
    now: { steps: [{ file: "now.svg", text: "Empty" }] },
    sees: (shown) => [
      shown.getByRole("img", { name: "Full" }),
      shown.getByRole("img", { name: "Empty" }),
    ],
    at: "Empty",
  },
  {
    kind: "link",
    was: { url: "http://localhost:4100/shop" },
    now: { url: "http://localhost:4200/shop" },
    sees: (shown) => [
      shown.locator('a[href="http://localhost:4100/shop"]'),
      shown.locator('a[href="http://localhost:4200/shop"]'),
    ],
  },
  {
    kind: "page",
    was: { text: "<button>Old one</button>" },
    now: { text: '<button data-place="New one">New one</button>' },
    sees: (shown) => [
      shown.frameLocator("iframe >> nth=0").getByRole("button", { name: "Old one" }),
      shown.frameLocator("iframe >> nth=1").getByRole("button", { name: "New one" }),
    ],
    at: "New one",
    leads: "iframe >> nth=1",
  },
];

for (const { kind, was, now, sees, at, leads } of KINDS) {
  test(`${kind} has a switch between its versions, and a letter leads into it by keyboard`, async ({
    page,
    server,
  }) => {
    const points = at ? { A: at } : {};
    const versions = [
      { name: "Before", ...was },
      { name: "Now", ...now, points },
    ];
    const stop = stopOf([{ kind, name: "Both", versions }]);
    const files = ["was", "now"].map((name) => ({
      name: `${name}.svg`,
      type: "image/svg+xml" as const,
      content: PICTURE(name === "was" ? "red" : "green"),
    }));
    const changes = [
      wholeFile("src/old.py", [" start()", "+take_one()"]),
      wholeFile("src/new.py", [" start()", "+take_two()"]),
    ];
    await page.goto(make(server, { title: stop.title, stops: [stop], files, changes })(1));
    const shown = page.getByRole("region", { name: /^Both/ });
    const [before, after] = sees(shown);
    await expect(after).toBeVisible();
    await expect(before).toBeHidden();
    await shown.getByRole("button", { name: "Before" }).click();
    await expect(before).toBeVisible();
    await expect(after).toBeHidden();
    if (kind === "pictures") {
      const width = (one: SVGElement | HTMLElement) => (one as HTMLImageElement).naturalWidth;
      await expect.poll(() => before.evaluate(width)).toBe(40);
    }

    if (!at) return;
    await page.getByRole("button", { name: `Letter A, at ${at}` }).focus();
    await page.keyboard.press("Enter");
    await expect(after).toBeVisible();
    await expect(shown.locator(leads ?? '[data-letter="A"]')).toBeFocused();
  });
}

test("a switch shows one version after the other, and what differs is marked", async ({
  page,
  server,
}) => {
  const versions = [
    { name: "Before", text: "visit,ms\nfirst,812\nsecond,807" },
    { name: "Now", text: "visit,ms\nfirst,812\nsecond,31" },
  ];
  await draw(page, server, stopOf([{ kind: "table", name: "Times", versions }]));
  await expect(page.getByRole("button", { name: "Now" })).toHaveAttribute("aria-pressed", "true");
  await expect(page.locator("td.differs")).toHaveText(["31"]);
  await page.getByRole("button", { name: "Before" }).click();
  await expect(page.locator("td.differs")).toHaveText(["807"]);
});

test("a chart can be read as a table", async ({ page, server }) => {
  const text = "day,sold\nMon,12\nTue,9";
  await draw(page, server, stopOf([{ kind: "chart", name: "Sales", text }]));
  await expect(page.locator("svg.chart .bar")).toHaveCount(2);
  await page.getByRole("button", { name: "Numbers" }).click();
  await expect(thing(page, "Sales").getByRole("row")).toHaveText(["daysold", "Mon 12", "Tue 9"]);
});

test("a letter in the words leads to its place, with the keyboard too", async ({
  page,
  server,
}) => {
  const filler = Array.from({ length: 80 }, (_, index) => `line ${index}`).join("\n");
  const versions = [
    { name: "Old", text: `${filler}\nkept a.txt`, points: { B: "kept a.txt" } },
    { name: "New", text: `${filler}\nmoved a.txt` },
  ];
  const show = [
    { kind: "table" as const, name: "Runs", text: "run\none\ntwo", points: { A: "two" } },
    { kind: "text" as const, name: "Output", versions },
  ];
  await draw(page, server, stopOf(show, "(A) The second.\n\n(B) It stayed.\n\n(C) Nothing."));

  await page.getByRole("button", { name: "Letter A, at two" }).focus();
  await page.keyboard.press("Enter");
  await expect(letter(page, "Runs")).toBeFocused();

  // It stands in the other version, far down.
  await page.getByRole("button", { name: "Letter B, at kept a.txt" }).focus();
  await page.keyboard.press("Enter");
  await expect(letter(page, "Output", "B")).toBeFocused();
  await expect(letter(page, "Output", "B")).toBeInViewport();

  await expect(page.locator(".stop-words")).toContainText("(C) Nothing.");
  await expect(page.getByRole("button", { name: /^Letter C/ })).toHaveCount(0);
});

test("code is shown where it changed and where a letter stands", async ({ page, server }) => {
  const lines = Array.from(
    { length: 40 },
    (_, index) => `${index === 9 ? "+" : " "}step_${index + 1}()`,
  );
  const show = [{ kind: "code" as const, file: "src/steps.py", points: { A: "step_30()" } }];
  await draw(page, server, stopOf(show), [wholeFile("src/steps.py", lines)]);
  const code = thing(page, "src/steps.py");
  await expect(code.locator(".line-number").first()).toHaveText("7");
  await expect(code.locator(".line.added")).toContainText("step_10()");
  await expect(code.locator(".line.lettered")).toContainText("step_30()");
  await code.getByRole("button", { expanded: true }).click();
  await expect(code.locator(".line")).toHaveCount(0);
  await page.getByRole("button", { name: "Letter A, at step_30()" }).click();
  await expect(letter(page, "src/steps.py")).toBeFocused();
});

test("a letter opens the version that it stands in, also where the code was folded", async ({
  page,
  server,
}) => {
  const versions = [
    { name: "Before", file: "src/old.py", points: { B: "take_one()" } },
    { name: "Now", file: "src/new.py", points: { A: "take_two()" } },
  ];
  const changes = [
    wholeFile("src/old.py", ["+take_one()"]),
    wholeFile("src/new.py", ["+take_two()"]),
  ];
  const words = "(A) Now.\n\n(B) Before.";
  await draw(page, server, stopOf([{ kind: "code", name: "Both", versions }], words), changes);
  await page.getByRole("button", { name: /new\.py/, expanded: true }).click();
  await expect(page.locator(".line")).toHaveCount(0);
  await page.getByRole("button", { name: "Letter B, at take_one()" }).click();
  await expect(page.locator('[data-letter="B"]')).toBeFocused();

  // Looking at the other version is no press of a letter.
  const now = page.getByRole("button", { name: "Now", exact: true });
  await now.click();
  await expect(page.locator('[data-letter="A"]')).toBeVisible();
  await expect(now).toBeFocused();
});

test("code with one version has the names of both", async ({ page, server }) => {
  const versions = [{ name: "After the fix", file: "src/new.py" }];
  const change = wholeFile("src/new.py", ["+take_two()"]);
  await draw(page, server, stopOf([{ kind: "code", name: "Taking", versions }]), [change]);
  await expect(page.getByText("Taking, After the fix")).toBeVisible();
});

test("what is not there says so, and the rest is drawn", async ({ page, server }) => {
  await draw(
    page,
    server,
    stopOf([
      { kind: "table", name: "Lost", file: "gone.csv" },
      { kind: "text", name: "Here", text: "still here" },
    ]),
  );
  await expect(page.getByText(/gone.csv could not be read/)).toBeVisible();
  await expect(page.getByText("still here")).toBeVisible();
});

test("a link opens in a tab of its own, one for each version", async ({ page, server }) => {
  const versions = [
    { name: "Before", url: "http://localhost:4100/shop" },
    { name: "Now", url: "http://localhost:4200/shop" },
  ];
  await draw(page, server, stopOf([{ kind: "link", name: "The shop", versions }]));
  const link = page.getByRole("link", { name: "Open ↗" });
  await expect(link).toHaveAttribute("href", "http://localhost:4200/shop");
  await expect(link).toHaveAttribute("target", "_blank");
  await page.getByRole("button", { name: "Before" }).click();
  await expect(link).toHaveAttribute("href", "http://localhost:4100/shop");
});

test.describe("a diagram", () => {
  const scripts = (page: Page) => {
    const loaded: string[] = [];
    page.on("request", (one) => one.resourceType() === "script" && loaded.push(one.url()));
    return loaded;
  };

  test("is drawn in the colours of the app, and only then is Mermaid loaded", async ({
    page,
    server,
  }) => {
    const loaded = scripts(page);
    await draw(page, server, stopOf([{ kind: "text", name: "Words", text: "no diagram" }]));
    await expect(thing(page, "Words")).toContainText("no diagram");
    // The app itself is one script.
    expect(loaded).toEqual([expect.stringMatching(/\/assets\/index-[^/]+\.js$/)]);
    const text = "flowchart TD\n  load[Load] -->|each night| sales[(Sales)]";
    await draw(page, server, {
      ...stopOf([{ kind: "diagram", name: "Flow", text, points: { A: "each night" } }]),
      title: "Another",
    });
    await expect(letter(page, "Flow")).toBeVisible();
    expect(loaded.length).toBeGreaterThan(1);
    const box = page.locator('.diagram [data-key="d2"] rect');
    const raised = await page.evaluate(() => {
      const probe = document.createElement("i");
      probe.style.color = "var(--raised)";
      document.body.append(probe);
      return getComputedStyle(probe).color;
    });
    await expect(box).toHaveCSS("fill", raised);
  });

  test("that cannot be drawn or is too long is its text", async ({ page, server }) => {
    const boxes = Array.from({ length: 300 }, (_, index) => `  a${index} --> a${index + 1}`);
    await draw(
      page,
      server,
      stopOf([
        { kind: "diagram", name: "Broken", text: "flowchart TD\n  a --> --> [" },
        { kind: "diagram", name: "Long", text: ["flowchart TD", ...boxes].join("\n") },
      ]),
    );
    await expect(thing(page, "Broken").locator(".line")).toHaveCount(2);
    await expect(thing(page, "Long").locator(".line")).toHaveCount(301);
  });

  test("with harmful words runs nothing and loads nothing", async ({ page, server }) => {
    const asked: string[] = [];
    page.on("request", (one) => one.url().includes("elsewhere") && asked.push(one.url()));
    const text = [
      '%%{init: {"securityLevel": "loose", "themeCSS": "* { background: url(//elsewhere.test/a) }"}}%%',
      "flowchart TD",
      `  a["<img src='//elsewhere.test/b' onerror='window.harmed = true'>Box"] --> b[Next]`,
      '  click b "javascript:window.harmed = true"',
      "  click a call harm()",
    ].join("\n");
    await draw(page, server, stopOf([{ kind: "diagram", name: "Harmful", text }]));
    await expect(page.locator(".diagram svg")).toBeVisible();
    await page.locator(".diagram svg").getByText("Next").click();
    await expect(page.locator(".diagram :is(a, script, style, image, img)")).toHaveCount(0);
    expect(await page.evaluate(() => "harmed" in window)).toBe(false);
    expect(asked).toEqual([]);
  });

  test("keeps only what draws, should Mermaid ever let more through", async ({ page, server }) => {
    await page.addInitScript(() => {
      const more = [
        '<a href="//elsewhere.test/a"><text>Linked</text></a>',
        '<image href="//elsewhere.test/b"/><script>window.harmed = true</script>',
        "<style>* { fill: red }</style><foreignObject/>",
        '<rect id="marked" onclick="window.harmed = true" fill="url(//elsewhere.test/c)"/>',
      ];
      const read = DOMParser.prototype.parseFromString;
      DOMParser.prototype.parseFromString = function (text, type) {
        const isDrawing = type === "image/svg+xml";
        const given = isDrawing ? `${text}`.replace(/<\/svg>\s*$/, `${more.join("")}</svg>`) : text;
        return read.call(this, given, type);
      };
    });
    const text = "flowchart TD\n  a[Load]";
    await draw(page, server, stopOf([{ kind: "diagram", name: "Flow", text }]));
    const drawing = page.locator(".diagram svg");
    await expect(drawing.getByText("Linked")).toBeAttached();
    const names = await drawing
      .locator("#marked")
      .evaluate((one) => one.getAttributeNames().join(" "));
    expect(names).toBe("id");
    await expect(drawing.locator("a, image, script, style, foreignObject")).toHaveCount(0);
  });
});

test.describe("an agent's own page", () => {
  // Without a screen, Chrome makes a closed-off frame as small as the emulated density of a phone is high.
  test.use({ deviceScaleFactor: 1 });
  const own = (html: string, points = {}) =>
    stopOf([{ kind: "page", name: "Try it", text: html, points }]);
  const inside = (page: Page) => page.frameLocator("iframe.own-page");

  test("runs its scripts, is as tall as it is, and has the letters at its parts", async ({
    page,
    server,
  }) => {
    const html = `<button>More</button><p data-place="Retry delay">1</p><script>
      document.querySelector("button").onclick = () => {
        const more = document.createElement("div");
        more.dataset.place = "Last try";
        more.textContent = "given up";
        more.style.height = "700px";
        document.body.append(more);
      };
    </script>`;
    await draw(page, server, {
      ...own(html, { A: "retry delay", B: "Last try" }),
      words: "(A) It waits.\n\n(B) It gives up.",
    });
    await expect(inside(page).getByRole("img", { name: "Letter A: Retry delay" })).toBeVisible();
    await expect(page.getByRole("button", { name: /^Letter B/ })).toHaveCount(0);
    await inside(page).getByRole("button", { name: "More" }).click();
    await expect(inside(page).getByRole("img", { name: "Letter B: Last try" })).toBeVisible();
    await page.getByRole("button", { name: "Letter B, at Last try" }).click();
    await expect(page.locator("iframe.own-page")).toBeFocused();
    const box = await page.locator("iframe.own-page").boundingBox();
    expect(box?.height).toBeGreaterThan(700);
  });

  test("gets nothing of Hopper, and nothing from elsewhere", async ({ page, server, context }) => {
    await context.route("**/*", (route) => {
      if (route.request().url().includes("elsewhere.test")) asked.push(route.request().url());
      return route.fallback();
    });
    const asked: string[] = [];
    const html = `<pre></pre><script>
      const tries = {
        cookie: () => document.cookie,
        storage: () => localStorage.length,
        session: () => sessionStorage.length,
        document: () => parent.document.title,
        address: () => parent.location.href,
        api: async () => (await fetch("${server.url}/api/v1/settings")).status,
        elsewhere: async () => (await fetch("https://elsewhere.test/a")).status,
        beacon: () => navigator.sendBeacon("https://elsewhere.test/b") && "queued",
        picture: () => new Promise((done, fail) => {
          const image = new Image();
          image.onload = () => done("loaded");
          image.onerror = () => fail(new Error("refused"));
          image.src = "https://elsewhere.test/c.png";
        }),
        script: () => new Promise((done, fail) => {
          const script = document.createElement("script");
          script.onload = () => done("loaded");
          script.onerror = () => fail(new Error("refused"));
          script.src = "${server.url}/icon.svg";
          document.body.append(script);
        }),
        tab: () => open("https://elsewhere.test/d").name,
      };
      (async () => {
        const got = [];
        for (const [name, go] of Object.entries(tries)) {
          try { got.push(name + ": " + (await go())); } catch {}
        }
        document.querySelector("pre").textContent = "tried all. got " + JSON.stringify(got);
      })();
    </script>`;
    await draw(page, server, own(html));
    await expect(inside(page).locator("pre")).toHaveText(/^tried all/);
    const got = await inside(page).locator("pre").textContent();
    // A browser may say that it queued what its policy then stops, so what arrives is what counts.
    expect(got?.replace('"beacon: queued"', "")).toBe("tried all. got []");
    expect(asked).toEqual([]);
    expect(server.calls).not.toContain("GET /api/v1/settings");
  });

  test("sends nothing out by WebRTC, also not from a frame of its own", async ({
    page,
    server,
  }) => {
    const outside = createSocket("udp4");
    let arrived = 0;
    outside.on("message", () => {
      arrived += 1;
    });
    await new Promise<void>((ready) => outside.bind(0, "127.0.0.1", ready));
    const html = readFileSync(join(import.meta.dirname, "way-out.html"), "utf8");
    await draw(page, server, own(html.replaceAll("PORT", `${outside.address().port}`)));
    await expect(inside(page).locator("pre")).toHaveText(/^tried all/);
    await expect(inside(page).locator("pre")).toHaveText("tried all. got []");
    outside.close();
    expect(arrived).toBe(0);
  });

  for (const [what, to] of [
    ["another site", "https://elsewhere.test/leave"],
    ["the app", "/"],
  ]) {
    test(`cannot leave for ${what}`, async ({ page, server, context }) => {
      const asked: string[] = [];
      await context.route("https://elsewhere.test/**", (route) => {
        asked.push(route.request().url());
        return route.fulfill({ body: "elsewhere" });
      });
      const html = `<p>still</p><script>location.href = new URL("${to}", "${server.url}").href</script>`;
      await draw(page, server, own(html));
      // What the browser puts in the place of an address that it refused.
      await expect.poll(() => page.frames()[1]?.url()).toBe("chrome-error://chromewebdata/");
      expect(asked).toEqual([]);
    });
  }
});
