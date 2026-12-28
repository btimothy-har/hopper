import { expect, expectToFit, type Page, test, WIDE_FONT } from "./stand";
import type { StandIn } from "./stand-in";
import { FOREMAN, OPERATOR } from "./workspace";

const AT = `worksite=${encodeURIComponent("/work/repo")}`;
const CHANNEL = `/#/channels/1?ticket=1&${AT}`;
const BOARD = `/#/tickets/1?${AT}`;
const AGENTS = "/#/channels/1?agents=list";
/** The narrowest a panel gets, and what it leaves of the conversation or the Board: 20rem each. */
const LEAST = 320;

const edge = (page: Page) => page.getByRole("separator", { name: "Width of the panel" });
const beside = (page: Page) => page.locator(".beside:not([hidden])");
const channel = (page: Page) => page.getByRole("region", { name: "#general" });
const board = (page: Page) => page.locator(".board-main");
const list = (page: Page) => page.getByRole("region", { name: "Conversations" });

function fill({ workspace }: StandIn): void {
  workspace.addWorksite("/work/repo");
  workspace.addAgent("/work/repo", OPERATOR);
  workspace.addAgent("/work/repo", FOREMAN);
  workspace.file(
    {
      worksite: "/work/repo",
      title: "Keep the basket when somebody signs in again",
      body: "Merge both.\n\n```\na line of code that is long enough to need a scroll of its own\n```",
      labels: [],
      parent: null,
    },
    FOREMAN,
  );
}

async function box(part: ReturnType<Page["locator"]>) {
  const found = await part.boundingBox();
  if (!found) throw new Error("not on the screen");
  return found;
}

const width = async (page: Page) => (await box(beside(page))).width;

/** Takes the edge to where the panel would be `to` pixels wide. */
async function drag(page: Page, to: number): Promise<void> {
  const grip = await box(edge(page));
  const panel = await box(beside(page));
  const at = { x: grip.x + grip.width / 2, y: grip.y + grip.height / 2 };
  await page.mouse.move(at.x, at.y);
  await page.mouse.down();
  await page.mouse.move(at.x + panel.width - to, at.y, { steps: 4 });
  await page.mouse.up();
}

test.describe("on a wide screen", () => {
  test.beforeEach(({ server }, { project }) => {
    test.skip(project.name === "phone", "a phone has no edge");
    fill(server);
  });
  test.use({ viewport: { width: 1600, height: 900 } });

  for (const [beneath, path, main] of [
    ["a channel", CHANNEL, channel],
    ["the Board", BOARD, board],
  ] as const) {
    test(`the edge beside ${beneath} sets the width, between two limits`, async ({ page }) => {
      await page.goto(path);
      await expect(beside(page)).toContainText("Merge both.");
      const usual = await width(page);
      await drag(page, usual + 100);
      expect(await width(page)).toBeCloseTo(usual + 100, 0);
      await drag(page, usual - 100);
      expect(await width(page)).toBeCloseTo(usual - 100, 0);

      await drag(page, 0);
      expect(await width(page)).toBeCloseTo(LEAST, 0);
      await drag(page, 1500);
      expect((await box(main(page))).width).toBeCloseTo(LEAST, 0);
      // Where it stopped is what is kept, so the way back starts at once.
      const widest = await width(page);
      await drag(page, widest - 50);
      expect(await width(page)).toBeCloseTo(widest - 50, 0);
    });
  }

  test("one width for every panel, which a reload keeps", async ({ page }) => {
    await page.goto(CHANNEL);
    await drag(page, 600);
    await page.reload();
    await expect(beside(page)).toContainText("Merge both.");
    expect(await width(page)).toBeCloseTo(600, 0);
    for (const path of [BOARD, AGENTS, "/#/board?agents=list"]) {
      await page.goto(path);
      await expect(edge(page)).toBeVisible();
      expect(await width(page), path).toBeCloseTo(600, 0);
    }
  });

  test("a double click gives the usual width back", async ({ page }) => {
    for (const path of [CHANNEL, BOARD]) {
      await page.goto(path);
      const usual = await width(page);
      await drag(page, 700);
      await edge(page).dblclick();
      expect(await width(page), path).toBeCloseTo(usual, 0);
      await page.reload();
      await expect(beside(page)).toContainText("Merge both.");
      expect(await width(page), path).toBeCloseTo(usual, 0);
    }
  });

  test("the edge takes the focus, and the arrow keys move it", async ({ page }) => {
    await page.goto(CHANNEL);
    const usual = await width(page);
    await edge(page).focus();
    await expect(edge(page)).toBeFocused();
    await page.keyboard.press("ArrowLeft");
    expect(await width(page)).toBeCloseTo(usual + 16, 0);
    await page.keyboard.press("ArrowRight");
    await page.keyboard.press("ArrowRight");
    expect(await width(page)).toBeCloseTo(usual - 16, 0);
    await page.keyboard.press("Shift+ArrowLeft");
    expect(await width(page)).toBeCloseTo(usual + 48, 0);
    const value = Number(await edge(page).getAttribute("aria-valuenow"));
    expect(value).toBeGreaterThan(0);
    expect(value).toBeLessThan(100);
    await page.reload();
    await expect(beside(page)).toContainText("Merge both.");
    expect(await width(page)).toBeCloseTo(usual + 48, 0);
    await edge(page).press("Enter");
    expect(await width(page)).toBeCloseTo(usual, 0);
  });

  test("a click on the edge changes nothing", async ({ page }) => {
    await page.goto(CHANNEL);
    await edge(page).click();
    expect(await page.evaluate(() => localStorage.getItem("hopper:panel-width"))).toBeNull();
  });
});

test.describe("in a window up to 68rem", () => {
  test.beforeEach(({ server }, { project }) => {
    test.skip(project.name === "phone", "the widths are set here");
    fill(server);
  });
  test.use({ viewport: { width: 1000, height: 800 } });

  test("a panel over the conversation leaves the list of channels free", async ({ page }) => {
    await page.goto(CHANNEL);
    const usual = await width(page);
    await drag(page, usual + 100);
    expect(await width(page)).toBeCloseTo(usual + 100, 0);
    await drag(page, 1000);
    const [panel, channels] = [await box(beside(page)), await box(list(page))];
    expect(panel.x).toBeCloseTo(channels.x + channels.width, 0);
  });

  test("the docked agents panel leaves the conversation usable", async ({ page }) => {
    await page.goto(AGENTS);
    await drag(page, 1000);
    expect((await box(channel(page))).width).toBeCloseTo(LEAST, 0);
    await drag(page, 0);
    expect(await width(page)).toBeCloseTo(LEAST, 0);
  });
});

test("a phone has no edge, and a kept width changes nothing there", async ({ page, server }, {
  project,
}) => {
  test.skip(project.name !== "phone", "a wider screen has one");
  fill(server);
  await page.addInitScript(() => localStorage.setItem("hopper:panel-width", "25"));
  for (const path of [CHANNEL, BOARD, AGENTS]) {
    await page.goto(path);
    await expect(beside(page)).toBeVisible();
    await expect(edge(page)).toBeHidden();
    expect(await width(page), path).toBe(page.viewportSize()?.width);
  }
});

for (const [setting, kept] of [
  ["narrowest", "1"],
  ["widest", "500"],
] as const) {
  test(`all fits at the ${setting} setting with the largest text`, async ({ page, server }, {
    project,
  }) => {
    test.skip(project.name === "phone", "the widths are set here");
    fill(server);
    await page.addInitScript((width) => {
      localStorage.setItem("hopper:text", "larger");
      localStorage.setItem("hopper:spacing", "roomy");
      localStorage.setItem("hopper:panel-width", width);
    }, kept);
    for (const path of [CHANNEL, BOARD, AGENTS, "/#/board?agents=ag_1"]) {
      await page.goto(path);
      await page.addStyleTag({ content: WIDE_FONT });
      await expect(beside(page).locator(".loading")).toHaveCount(0);
      for (const wide of [768, 900, 1089, 1280, 1920]) {
        await page.setViewportSize({ width: wide, height: 800 });
        const at = `${path} at ${wide} px`;
        await expectToFit(page, at);
        expect((await box(beside(page))).width, at).toBeGreaterThanOrEqual(LEAST - 1);
        const over = await page.evaluate(
          () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
        );
        expect(over, at).toBeLessThanOrEqual(0);
      }
    }
  });
}
