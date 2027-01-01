import { NOTHING } from "../../src/views/areas";
import { fill } from "../prototype/sample";
import { expect, expectToFit, type Page, test, WIDE_FONT } from "./stand";

const SHOP = "/work/tea-shop";
const TEXT = { Small: 1, Normal: 1.1, Large: 1.25, Larger: 1.4 };
const SPACING = {
  desktop: { Tight: 1, Normal: 1.35, Roomy: 1.75 },
  phone: { Tight: 1, Normal: 1.2, Roomy: 1.45 },
};

const tab = (page: Page, name: string) =>
  page.getByRole("navigation", { name: "Settings" }).getByRole("link", { name });

/** The names of the text sizes, and the pixels of each at factor 1. */
const NAMED_TEXT = {
  nav: 11,
  small: 12,
  detail: 13,
  body: 15,
  heading: 16,
  title: 17,
  lead: 18,
  display: 22,
  code: 20,
};

/** The pixels that each name comes to. */
const named = (page: Page) =>
  page.evaluate((names) => {
    const probe = document.body.appendChild(document.createElement("span"));
    const sizes = names.map((name) => {
      // A name that is gone leaves this size, which is none of them.
      probe.style.fontSize = `var(--text-${name}, 1px)`;
      return [name, Number.parseFloat(getComputedStyle(probe).fontSize)] as const;
    });
    probe.remove();
    return Object.fromEntries(sizes);
  }, Object.keys(NAMED_TEXT));

/** The pixels that a property of the first such part comes to. */
const px = (page: Page, selector: string, property: string) =>
  page
    .locator(selector)
    .first()
    .evaluate(
      (part, name) => Number.parseFloat(getComputedStyle(part).getPropertyValue(name)),
      property,
    );

/** Several kinds of text and several distances on the settings page, in pixels. */
async function measure(page: Page) {
  const text = {
    ...(await named(page)),
    pageTitle: await px(page, ".page-head h1", "font-size"),
    groupTitle: await px(page, "#settings-look", "font-size"),
    words: await px(page, ".settings-group .quiet", "font-size"),
    section: await px(page, ".sections a", "font-size"),
    step: await px(page, ".look-steps .chip", "font-size"),
  };
  const distances = {
    page: await px(page, ".settings", "padding-left"),
    group: await px(page, ".settings-group", "margin-bottom"),
    bar: await px(page, ".sections", "row-gap"),
    step: await px(page, ".look-steps .chip", "padding-left"),
  };
  // The tab with the look has no field.
  await tab(page, "Upkeep").click();
  const hint = await px(page, ".field-hint", "font-size");
  const field = await px(page, ".field", "margin-bottom");
  await tab(page, "Look").click();
  return { text: { ...text, hint }, distances: { ...distances, field } };
}

/** The same at factor 1. */
const TODAY = {
  text: {
    ...NAMED_TEXT,
    pageTitle: 17,
    groupTitle: 17,
    words: 15,
    section: 11,
    step: 13,
    hint: 13,
  },
  distances: { page: 20, group: 20, bar: 4, step: 10, field: 14 },
};

async function expectLook(page: Page, text: number, spacing: number): Promise<void> {
  const now = await measure(page);
  for (const [kind, factor] of [
    ["text", text],
    ["distances", spacing],
  ] as const) {
    for (const [name, today] of Object.entries(TODAY[kind])) {
      const found = (now[kind] as Record<string, number>)[name];
      expect(found, `${kind}: ${name} at factor ${factor}`).toBeCloseTo(today * factor, 1);
    }
  }
}

const step = (page: Page, group: string, name: string) =>
  page.getByRole("group", { name: group }).getByRole("button", { name, exact: true });

test("text size and spacing each scale all of their kind, at once and after a reload", async ({
  page,
  server,
}, { project }) => {
  const spacing = SPACING[project.name as keyof typeof SPACING];
  server.workspace.addWorksite(SHOP);
  await page.goto("/#/settings/look");

  // A browser that has chosen nothing.
  await expect(step(page, "Text size", "Normal")).toHaveAttribute("aria-pressed", "true");
  await expect(step(page, "Spacing", "Normal")).toHaveAttribute("aria-pressed", "true");
  await expectLook(page, TEXT.Normal, spacing.Normal);

  // Each step by itself.
  for (const [name, factor] of Object.entries(TEXT)) {
    await step(page, "Text size", name).click();
    await expectLook(page, factor, spacing.Normal);
  }
  await step(page, "Text size", "Normal").click();
  for (const [name, factor] of Object.entries(spacing)) {
    await step(page, "Spacing", name).click();
    await expectLook(page, TEXT.Normal, factor);
  }

  await step(page, "Text size", "Larger").click();
  await page.reload();
  await expect(step(page, "Text size", "Larger")).toHaveAttribute("aria-pressed", "true");
  await expect(step(page, "Spacing", "Roomy")).toHaveAttribute("aria-pressed", "true");
  await expectLook(page, TEXT.Larger, spacing.Roomy);
});

for (const spacing of ["tight", "normal", "roomy"]) {
  test(`the largest text with ${spacing} spacing breaks nothing`, async ({ page, server }) => {
    fill(server.workspace);
    const large = { model: "maker/large", effort: "high" };
    const levels = { job_high: large, job_default: large, job_low: large };
    server.workspace.setSettings({ models: { first: { ...NOTHING, ...levels } } });
    await page.addInitScript((chosen) => {
      localStorage.setItem("hopper:text", "larger");
      localStorage.setItem("hopper:spacing", chosen);
    }, spacing);

    await page.goto("/#/channels");
    await page.addStyleTag({ content: WIDE_FONT });
    // A count stays on the corner of its icon: no taller than it, and clear of most of it.
    const badged = page.locator(".sections a:has(.unread)");
    await expect(badged.first()).toBeVisible();
    for (const link of await badged.all()) {
      const icon = await link.locator(".icon").boundingBox();
      const badge = await link.locator(".unread").boundingBox();
      if (!icon || !badge) throw new Error("no icon or no count");
      expect(badge.height).toBeLessThanOrEqual(icon.height);
      expect(badge.x).toBeGreaterThanOrEqual(icon.x + icon.width * 0.75);
    }
    // The + that opens a channel is on the line of what stands beside it. It is the sign that is measured:
    // a button too small for it stays in line while the sign drops out below.
    const head = page.locator(".worksite-group header").first();
    const middle = (selector: string) =>
      head.locator(selector).evaluate((part) => {
        const range = document.createRange();
        range.selectNodeContents(part);
        const words = document.createTreeWalker(part, NodeFilter.SHOW_TEXT);
        let last: Node | null = null;
        while (words.nextNode()) last = words.currentNode;
        if (last) range.selectNodeContents(last);
        const box = range.getBoundingClientRect();
        return box.y + box.height / 2;
      });
    const line = await middle(".presence");
    expect(Math.abs((await middle(".icon-button")) - line), "the + is off its line").toBeLessThan(
      3,
    );
    expect(Math.abs((await middle(".category")) - line), "the name is off its line").toBeLessThan(
      3,
    );
    await expectToFit(page, "channels");

    await page.goto("/#/board");
    await page.addStyleTag({ content: WIDE_FONT });
    await expect(page.locator(".card").first()).toBeVisible();
    const over = await page
      .locator(".board")
      .evaluate((board) => board.scrollWidth - board.clientWidth);
    expect(over, "the board scrolls sideways").toBeLessThanOrEqual(0);
    await expectToFit(page, "board");

    for (const hash of ["channels/1", `tickets/2?worksite=${encodeURIComponent(SHOP)}`]) {
      await page.goto(`/#/${hash}`);
      await page.addStyleTag({ content: WIDE_FONT });
      await expectToFit(page, hash);
    }
    await page.goto("/#/settings/look");
    await page.addStyleTag({ content: WIDE_FONT });
    await expect(page.getByRole("heading", { name: "Look" })).toBeVisible();
    await expectToFit(page, "look");
    await tab(page, "Agents").click();
    await expect(page.getByRole("group", { name: "Jobs" })).toBeVisible();
    await expectToFit(page, "agents");

    // In the form of a worksite there is the least room.
    await tab(page, "Worksites").click();
    await page.getByRole("button", { name: "Edit: Tea shop" }).click();
    const jobs = page.getByRole("dialog").getByRole("region", { name: "Jobs" });
    await jobs.getByRole("button", { name: "Configure: Jobs" }).click();
    const boxes = await jobs.locator(".levels .field").all();
    expect(boxes.length).toBe(6);
    for (const box of boxes) {
      const over = await box.evaluate((field) => {
        const edge = field.getBoundingClientRect().right;
        return Math.max(...[...field.children].map((p) => p.getBoundingClientRect().right - edge));
      });
      expect(over, "a picker is wider than its column").toBeLessThanOrEqual(1);
    }
  });
}

const LARGEST: Record<string, string> = { "hopper:text": "larger", "hopper:spacing": "roomy" };

// Between a phone and a desktop the side bars leave a page the least room, so widths in between are tried.
for (const [what, chosen] of [
  ["nothing chosen", {} as Record<string, string>],
  ["the largest of both", LARGEST],
] as const) {
  test(`no page is wider than its window with ${what}`, async ({ page, server }, { project }) => {
    test.skip(project.name === "phone", "the widths are set here");
    fill(server.workspace);
    await page.addInitScript((held) => {
      for (const [name, value] of Object.entries(held)) localStorage.setItem(name, value);
    }, chosen);
    const shop = encodeURIComponent(SHOP);
    for (const hash of [
      "channels",
      "channels/1",
      "board",
      `tickets/2?worksite=${shop}`,
      "settings/agents",
      "settings/worksites",
      "settings/look",
      "settings/upkeep",
      "agents",
      "agents/ag_1",
      "agents/ag_2",
    ]) {
      await page.goto(`/#/${hash}`);
      await page.addStyleTag({ content: WIDE_FONT });
      await expect(page.locator(".page-head h1, .sidebar-title").first()).toBeAttached();
      await expect(page.locator(".loading")).toHaveCount(0);
      for (const width of [320, 393, 768, 800, 900, 1089, 1280]) {
        await page.setViewportSize({ width, height: 800 });
        const at = `${hash} at ${width}px`;
        await expectToFit(page, at);
        const found = await page.evaluate(() => {
          const root = document.documentElement;
          const title = [...document.querySelectorAll(".page-head h1")].find(
            (one) => one.getClientRects().length > 0,
          );
          return {
            over: root.scrollWidth - root.clientWidth,
            // A short title is whole, and a long one keeps enough to tell it by.
            cut: title ? Math.min(title.scrollWidth, 80) - title.clientWidth : 0,
          };
        });
        expect(found.over, `${at} scrolls sideways`).toBeLessThanOrEqual(0);
        expect(found.cut, `${at}: the title is squeezed`).toBeLessThanOrEqual(0);
      }
    }
  });
}

for (const [what, chosen, namesWhole] of [
  ["nothing chosen", {} as Record<string, string>, true],
  ["the largest of both", LARGEST, false],
] as const) {
  test(`a card keeps its number whole with ${what}`, async ({ page, server }, { project }) => {
    test.skip(project.name === "phone", "the widths are set here");
    const { workspace } = server;
    for (const name of ["field-notes", "hopper-server"]) {
      workspace.addWorksite(`/work/${name}`, name);
      workspace.file(
        { worksite: `/work/${name}`, title: "A ticket", body: "Words.", labels: [], parent: null },
        { kind: "human" },
      );
      // What `file` gives back is a copy, so the number is set on the ticket that the stand-in holds.
      Object.assign(workspace.tickets.at(-1) ?? {}, { number: 142 });
    }
    await page.addInitScript((held) => {
      for (const [name, value] of Object.entries(held)) localStorage.setItem(name, value);
    }, chosen);
    await page.goto("/#/board");
    await page.addStyleTag({ content: WIDE_FONT });
    await expect(page.locator(".card")).toHaveCount(2);
    for (const width of [768, 1024, 1280]) {
      await page.setViewportSize({ width, height: 800 });
      for (const head of await page.locator(".card-head").all()) {
        const found = await head.evaluate((part) => {
          const number = part.querySelector(":scope > span:last-child");
          const name = part.querySelector(".worksite-name");
          if (!number || !name) throw new Error("no number or no name");
          const range = document.createRange();
          range.selectNodeContents(number);
          return {
            lines: new Set([...range.getClientRects()].map((box) => Math.round(box.y))).size,
            cut: name.scrollWidth - name.clientWidth,
            name: name.textContent,
            number: number.textContent,
          };
        });
        expect(found.number, `the number beside ${found.name}`).toBe("#142");
        expect(found.lines, `the number beside ${found.name} at ${width}px`).toBe(1);
        if (namesWhole) expect(found.cut, `${found.name} is cut at ${width}px`).toBe(0);
      }
    }
  });
}

test("on a phone, a picker with nothing chosen shows that whole at the largest text", async ({
  page,
  server,
}, { project }) => {
  test.skip(project.name !== "phone", "side by side there is room");
  fill(server.workspace);
  await page.addInitScript((held) => {
    for (const [name, value] of Object.entries(held)) localStorage.setItem(name, value);
  }, LARGEST);
  /** Of the pickers that say "Engine default", how many there are and which are narrower than those words need. */
  const pickers = () =>
    page.locator("select").evaluateAll((all: HTMLSelectElement[]) => {
      const seen = all.filter(
        (one) =>
          one.getClientRects().length > 0 && one.selectedOptions[0]?.text === "Engine default",
      );
      const cut = seen.flatMap((select) => {
        const alone = select.cloneNode() as HTMLSelectElement;
        alone.add(new Option("Engine default"));
        // In its field it would be stretched to the width that it is to be compared with.
        alone.style.width = "max-content";
        select.parentElement?.append(alone);
        const over = alone.offsetWidth - select.offsetWidth;
        alone.remove();
        const name = select.getAttribute("aria-label") ?? "a picker";
        return over > 1 ? [`${name}: ${over}px short`] : [];
      });
      return { count: seen.length, cut };
    });

  for (const width of [320, 393]) {
    await page.setViewportSize({ width, height: 800 });
    await page.goto("/#/settings/agents");
    await page.addStyleTag({ content: WIDE_FONT });
    await expect(page.getByRole("group", { name: "Jobs" })).toBeVisible();
    const agents = await pickers();
    expect(agents.count).toBeGreaterThan(5);
    expect(agents.cut, `on the Agents tab at ${width}px`).toEqual([]);
    await expectToFit(page, `agents at ${width}px`);

    await page.goto("/#/settings/worksites");
    const heading = await page.getByRole("heading", { name: "Worksites", level: 2 }).boundingBox();
    const card = await page.locator(".settings-worksite").first().boundingBox();
    const gap = (card?.y ?? 0) - ((heading?.y ?? 0) + (heading?.height ?? 0));
    expect(gap, "the heading lies on the first card").toBeGreaterThan(6);

    await page.getByRole("button", { name: "Edit: Tea shop" }).click();
    const jobs = page.getByRole("dialog").getByRole("region", { name: "Jobs" });
    await jobs.getByRole("button", { name: "Configure: Jobs" }).click();
    await expect(jobs.locator(".levels-field").first()).toBeVisible();
    const inDialog = await pickers();
    // The model and the effort of Default, where High and Low say that they take its.
    expect(inDialog.count).toBeGreaterThanOrEqual(2);
    expect(inDialog.cut, `in the dialog at ${width}px`).toEqual([]);
    await expectToFit(page, `a worksite's dialog at ${width}px`);
    await page.getByRole("dialog").getByRole("button", { name: "Cancel" }).click();
  }
});
