import { expect, expectToFit, test } from "./stand";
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

test("every section fits on a narrow phone with the largest text", async ({ page }) => {
  await page.setViewportSize({ width: 320, height: 568 });
  await page.addInitScript(() => localStorage.setItem("hopper:text", "larger"));
  await page.goto("/");
  await expect(page.locator(".sections a")).toHaveCount(5);
  await expectToFit(page, "the board");
  const words = await page.locator(".sections a > span").evaluateAll((all) =>
    all.map((word) => {
      const { left, right, top, bottom } = word.getBoundingClientRect();
      const cut = word.scrollWidth - word.clientWidth;
      return { name: word.textContent, left, right, top, bottom, cut };
    }),
  );
  let past = 0;
  for (const { name, left, right, cut } of words) {
    expect(cut, `${name} is there as a whole`).toBeLessThanOrEqual(0);
    expect(left, `${name} begins after the one before it`).toBeGreaterThanOrEqual(past);
    past = right;
  }
  expect(past).toBeLessThanOrEqual(320);
  const short = words.filter(({ name }) => name !== "Walkthroughs");
  expect(new Set(short.map(({ bottom }) => bottom)).size, "they stand side by side").toBe(1);
  const size = await page
    .locator(".sections a")
    .first()
    .evaluate((one) => Number.parseFloat(getComputedStyle(one).lineHeight));
  expect(short.map(({ top, bottom }) => Math.round(bottom - top))).toEqual(Array(4).fill(size));
});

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
