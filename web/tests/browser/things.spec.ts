import type { Stop } from "../../src/walkthrough/things";
import { type Bench, readSample, sampleNames, tidy } from "../bench/samples";
import { expect, type Page, test } from "./stand";
import type { StandIn } from "./stand-in";

const stopOf = (show: Parameters<typeof tidy>[0][], words = "(A) Here."): Stop => ({
  title: "A stop",
  words,
  show: show.map(tidy),
});

async function draw(page: Page, server: StandIn, stop: Stop, rest: Partial<Bench> = {}) {
  server.benches.set("one", { stops: [stop], code: [], files: {}, ...rest });
  await page.goto("/tests/bench/index.html#one/1");
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(stop.title);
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
    const bench = readSample(name);
    server.benches.set(name, bench);
    const said = complaints(page);
    for (const [index, stop] of bench.stops.entries()) {
      await page.goto(`/tests/bench/index.html#${name}/${index + 1}`);
      await expect(page.getByRole("heading", { level: 1 })).toHaveText(stop.title);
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
  const lines = Array.from({ length: 40 }, (_, index) => ({
    sign: index === 9 ? ("+" as const) : (" " as const),
    number: index + 1,
    text: `step_${index + 1}()`,
  }));
  const file = { path: "src/steps.py", state: "changed" as const, added: 1, removed: 0, lines };
  const show = [{ kind: "code" as const, file: "src/steps.py", points: { A: "step_30()" } }];
  await draw(page, server, stopOf(show), { code: [file] });
  const code = thing(page, "src/steps.py");
  await expect(code.locator(".line-number").first()).toHaveText("7");
  await expect(code.locator(".line.added")).toContainText("step_10()");
  await expect(code.locator(".line.lettered")).toContainText("step_30()");
  await code.getByRole("button").click();
  await expect(code.locator(".line")).toHaveCount(0);
  await page.getByRole("button", { name: "Letter A, at step_30()" }).click();
  await expect(letter(page, "src/steps.py")).toBeFocused();
});

test("what is not there says so, and the rest is drawn", async ({ page, server }) => {
  await draw(
    page,
    server,
    stopOf([
      { kind: "code", file: "src/gone.py" },
      { kind: "table", name: "Lost", file: "gone.csv" },
      { kind: "text", name: "Here", text: "still here" },
    ]),
  );
  await expect(page.getByText("src/gone.py is not there.")).toBeVisible();
  await expect(page.getByText("gone.csv could not be read.")).toBeVisible();
  await expect(page.getByText("still here")).toBeVisible();
});

test("a link opens in a tab of its own, and one that is no address is only text", async ({
  page,
  server,
}) => {
  const versions = [
    { name: "Running", url: "http://localhost:4100/shop" },
    { name: "Harmful", url: "javascript:alert(1)" },
  ];
  await draw(page, server, stopOf([{ kind: "link", name: "The shop", versions }]));
  const link = page.getByRole("link", { name: "Open ↗" });
  await expect(link).toHaveAttribute("href", "http://localhost:4100/shop");
  await expect(link).toHaveAttribute("target", "_blank");
  await page.getByRole("button", { name: "Harmful" }).click();
  await expect(page.getByText("javascript:alert(1)")).toBeVisible();
  await expect(link).toHaveCount(0);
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
    const before = loaded.length;
    const text = "flowchart TD\n  load[Load] -->|each night| sales[(Sales)]";
    server.benches.set("two", {
      stops: [stopOf([{ kind: "diagram", name: "Flow", text, points: { A: "each night" } }])],
      code: [],
      files: {},
    });
    await page.goto("/tests/bench/index.html#two/1");
    await expect(letter(page, "Flow")).toBeVisible();
    expect(loaded.length).toBeGreaterThan(before);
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
      "  style a fill:url(//elsewhere.test/c)",
    ].join("\n");
    await draw(page, server, stopOf([{ kind: "diagram", name: "Harmful", text }]));
    await expect(page.locator(".diagram svg")).toBeVisible();
    await page.locator(".diagram svg").getByText("Next").click();
    await expect(page.locator(".diagram :is(a, script, style, image, img)")).toHaveCount(0);
    expect(await page.evaluate(() => "harmed" in window)).toBe(false);
    expect(asked).toEqual([]);
  });
});

test.describe("an agent's own page", () => {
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
    server.calls.length = 0;
    const html = `<pre></pre><script>
      const tries = {
        cookie: () => document.cookie,
        storage: () => localStorage.length,
        session: () => sessionStorage.length,
        document: () => parent.document.title,
        address: () => parent.location.href,
        api: async () => (await fetch("${server.url}/api/v1/me")).status,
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
    expect(server.calls.filter((call) => !call.includes("/changes"))).toEqual([]);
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
      await page.waitForTimeout(300);
      expect(asked).toEqual([]);
      // A browser shows a page of its own in place of one that it refused.
      const texts = await Promise.all(
        page
          .frames()
          .map((frame) => frame.evaluate(() => document.body?.innerText ?? "").catch(() => "")),
      );
      expect(texts.slice(1).join()).not.toMatch(/elsewhere|Hopper/);
    });
  }
});
