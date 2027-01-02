import { addStyle, expect, expectToFit, test, WIDE_FONT } from "./stand";
import { OPERATOR } from "./workspace";

test("every section opens and says which one it is", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Board");
  for (const [link, title] of [
    ["Channels", "Channels"],
    ["Walkthroughs", "Walkthroughs"],
    ["Agents", "Agents"],
    ["Settings", "Settings"],
    ["Board", "Board"],
  ] as const) {
    await page.getByRole("link", { name: link, exact: true }).click();
    await expect(page.getByRole("heading", { level: 1 })).toHaveText(title);
    await expect(page.getByRole("link", { name: link, exact: true })).toHaveAttribute(
      "aria-current",
      "page",
    );
    await expect(page).toHaveTitle(`${title} · Hopper`);
  }
});

test("the title follows what is open, also on the way back to a list", async ({ page, server }) => {
  server.workspace.addWorksite("/work/repo");
  server.workspace.addAgent("/work/repo", OPERATOR);
  for (const [list, open, title] of [
    ["Channels", "channels/1", "#general"],
    ["Agents", "agents/ag_1", "kestrel"],
  ] as const) {
    await page.goto(`/#/${open}`);
    await expect(page).toHaveTitle(`${title} · Hopper`);
    await page.getByRole("link", { name: list, exact: true }).click();
    await expect(page).toHaveTitle(`${list} · Hopper`);
  }
});

test("an unknown address says so and leads back", async ({ page }) => {
  await page.goto("/#/nowhere");
  await page.getByRole("link", { name: "Open the board" }).click();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Board");
});

test("the sections stand at the side, and on a phone along the bottom", async ({ page }, {
  project,
}) => {
  await page.goto("/");
  const nav = await page.getByRole("navigation", { name: "Sections" }).boundingBox();
  const view = page.viewportSize();
  if (!nav || !view) throw new Error("nothing was laid out");
  if (project.name === "phone") {
    expect(nav.width).toBe(view.width);
    expect(nav.y + nav.height).toBeCloseTo(view.height, 0);
  } else {
    expect(nav.x).toBe(0);
    expect(nav.height).toBe(view.height);
  }
});

for (const [font, style] of [
  ["its own font", ""],
  ["a wide font", WIDE_FONT],
] as const) {
  test(`every section fits on a narrow phone with the largest text in ${font}`, async ({
    page,
  }) => {
    await page.setViewportSize({ width: 320, height: 568 });
    await page.addInitScript(() => localStorage.setItem("hopper:text", "larger"));
    await page.goto("/");
    await expect(page.locator(".sections a")).toHaveCount(5);
    await addStyle(page, style);
    await expectToFit(page, "the board");
    const entries = await page.locator(".sections a").evaluateAll((all) =>
      all.map((entry) => {
        const box = entry.getBoundingClientRect();
        const word = entry.querySelector("span") as HTMLElement;
        const { left, right, height } = word.getBoundingClientRect();
        const lines = Math.round(height / Number.parseFloat(getComputedStyle(word).lineHeight));
        const isWhole = left >= box.left - 0.5 && right <= box.right + 0.5;
        const isCut = word.scrollWidth > word.clientWidth || !isWhole;
        return {
          name: word.textContent,
          left: box.left,
          right: box.right,
          top: box.top,
          isCut,
          lines,
        };
      }),
    );
    const start = entries[0]?.left;
    let before = entries[0];
    for (const entry of entries) {
      expect(entry.isCut, `${entry.name} is cut`).toBe(false);
      expect(entry.right, `${entry.name} ends in the window`).toBeLessThanOrEqual(320);
      // Only the first of a row may stand lower than the one before it.
      if (entry.left !== start) expect(entry.top, `${entry.name} is in line`).toBe(before?.top);
      if (entry.name !== "Walkthroughs") expect(entry.lines, `${entry.name} has one line`).toBe(1);
      before = entry;
    }
  });
}

test("an address that changes as soon as the page is there still opens", async ({ page }) => {
  await page.addInitScript(() => {
    const watch = new MutationObserver(() => {
      if (!document.querySelector("h1")) return;
      watch.disconnect();
      location.hash = "#/agents";
    });
    watch.observe(document, { childList: true, subtree: true });
  });
  await page.goto("/");
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Agents");
});
