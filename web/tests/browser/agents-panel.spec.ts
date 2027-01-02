import { addStyle, expect, expectToFit, type Page, test, WIDE_FONT } from "./stand";
import type { StandIn } from "./stand-in";
import { FOREMAN, OPERATOR } from "./workspace";

const REPO = "/work/repo";
const OTHER = "/work/other";
const HERON = {
  kind: "operator",
  agent_id: "ag_3",
  floor_id: "fl_2",
  job: { id: "jb_3", name: "heron" },
} as const;

const toggle = (page: Page) => page.getByRole("button", { name: /^Agents/ });
const panel = (page: Page) => page.locator(".agents-panel");
const row = (page: Page, name: string) => panel(page).getByRole("link", { name: new RegExp(name) });
const about = (page: Page) => panel(page).getByRole("region", { name: "About this agent" });
const session = (page: Page, name: string) => panel(page).getByRole("region", { name });
const close = (page: Page) => panel(page).getByRole("button", { name: "Close the agents" });
// Hidden ones too: a covered channel keeps what is written in it.
const writing = (page: Page, channel = "general") =>
  page.getByRole("textbox", { name: `Write in #${channel}`, includeHidden: true });
const closeTicket = async (page: Page, phone: boolean) => {
  await page
    .getByRole("link", { name: phone ? "Back" : "Close the ticket" })
    .filter({ visible: true })
    .last()
    .click();
};

/** Two worksites: the first has a Job that waits and a Foreman, the other a Job of its own. */
function fill(server: StandIn): { design: number; ideas: number } {
  const { workspace } = server;
  workspace.addWorksite(REPO);
  workspace.addWorksite(OTHER);
  workspace.addAgent(REPO, OPERATOR);
  workspace.addAgent(REPO, FOREMAN);
  workspace.addAgent(OTHER, HERON);
  workspace.setState("ag_1", { state: "blocked", on: "question", line: "Which one?" });
  workspace.setState("ag_3", { state: "failed", line: "No sign-in." });
  workspace.file(
    { worksite: REPO, title: "Keep the basket", body: "Merge both.", labels: [], parent: null },
    FOREMAN,
  );
  workspace.act(REPO, 1, { action: "promote" });
  workspace.act(REPO, 1, { action: "claim" }, OPERATOR);
  return {
    design: workspace.addChannel(REPO, "design"),
    ideas: workspace.addChannel(OTHER, "ideas"),
  };
}

test("the toggle opens the agents of the channel's worksite, and counts those that wait", async ({
  page,
  server,
}, { project }) => {
  fill(server);
  await page.goto("/#/channels/1");
  await expect(toggle(page)).toContainText("1");
  await expect(panel(page)).toHaveCount(0);
  await writing(page).fill("Half a sentence");
  await toggle(page).click();
  await expect(row(page, "kestrel")).toContainText("Blocked");
  await expect(row(page, "Foreman")).toBeVisible();
  await expect(row(page, "heron")).toHaveCount(0);
  await expectToFit(page, "the panel");
  // The sections are as before, with the agents of every worksite.
  const sections = page.getByRole("navigation", { name: "Sections" });
  await expect(sections.getByRole("link", { name: /^Agents/ })).toContainText("2");
  await expect(sections.getByRole("link", { name: /^Channels/ })).toHaveText("Channels");

  server.workspace.setState("ag_1", { state: "working" });
  await expect(row(page, "kestrel")).toContainText("Working");
  if (project.name !== "phone") await expect(toggle(page)).toHaveText("Agents");
  await close(page).click();
  await expect(panel(page)).toHaveCount(0);
  await expect(writing(page)).toHaveValue("Half a sentence");
});

test("closed agents are shown when asked for, those of this worksite", async ({ page, server }) => {
  fill(server);
  server.workspace.setState("ag_2", { state: "closed", note: null });
  server.workspace.setState("ag_3", { state: "closed", note: null });
  await page.goto("/#/channels/1");
  await toggle(page).click();
  await expect(row(page, "kestrel")).toBeVisible();
  await expect(row(page, "Foreman")).toHaveCount(0);
  await panel(page).getByLabel("Show closed agents").check();
  await expect(row(page, "Foreman")).toBeVisible();
  await expect(row(page, "heron")).toHaveCount(0);
});

test("a session opens in place of the list, and the address keeps it", async ({ page, server }) => {
  fill(server);
  await page.goto("/#/channels/1");
  await writing(page).fill("Half a sentence");
  await toggle(page).click();
  await row(page, "kestrel").click();
  await expect(about(page)).toContainText("Which one?");
  await expect(page).toHaveURL(/#\/channels\/1\?agents=ag_1$/);
  await expect(page).toHaveTitle("#general · Hopper");
  await expect(
    session(page, "kestrel").getByRole("link", { name: "Open on a page of its own" }),
  ).toHaveAttribute("href", "#/agents/ag_1");
  await expectToFit(page, "a session in the panel");

  await page.reload();
  await expect(about(page)).toContainText("Which one?");
  await expect(writing(page)).toHaveValue("Half a sentence");
  await session(page, "kestrel").getByRole("link", { name: "Back" }).click();
  await expect(row(page, "Foreman")).toBeVisible();
  await expect(about(page)).toHaveCount(0);
});

test("a ticket lies on top, and closing it brings back what was there", async ({ page, server }, {
  project,
}) => {
  const phone = project.name === "phone";
  fill(server);
  await page.goto("/#/channels/1");
  await writing(page).fill("Half a sentence");
  await toggle(page).click();
  await row(page, "kestrel").click();
  await session(page, "kestrel").getByRole("button", { name: "Terminal" }).click();
  await about(page).getByText("Tickets and working copy").click();
  await about(page).getByRole("link", { name: "#1 Keep the basket" }).click();
  await expect(page.getByRole("region", { name: "#1 Keep the basket" })).toBeVisible();
  await expect(panel(page)).toBeHidden();
  await closeTicket(page, phone);
  await expect(about(page)).toBeVisible();
  await expect(panel(page).getByRole("button", { name: "Terminal" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  await expect(writing(page)).toHaveValue("Half a sentence");
});

test("another channel keeps the agent, and another worksite shows its own", async ({
  page,
  server,
}, { project }) => {
  test.skip(project.name === "phone", "there the panel covers the channels");
  const { design, ideas } = fill(server);
  await page.goto("/#/channels/1");
  await writing(page).fill("Half a sentence");
  await toggle(page).click();
  await row(page, "kestrel").click();
  const list = page.getByRole("region", { name: "Conversations" });
  await list.getByRole("link", { name: /design/ }).click();
  await expect(page).toHaveURL(new RegExp(`channels/${design}\\?agents=ag_1$`));
  await expect(about(page)).toBeVisible();

  await list.getByRole("link", { name: /ideas/ }).click();
  await expect(page).toHaveURL(new RegExp(`channels/${ideas}$`));
  await expect(row(page, "heron")).toBeVisible();
  await expect(row(page, "kestrel")).toHaveCount(0);
  await expect(toggle(page)).toContainText("1");

  await list.getByRole("link", { name: /design/ }).click();
  await list
    .getByRole("link", { name: /general/ })
    .first()
    .click();
  await expect(writing(page)).toHaveValue("Half a sentence");
  // An address that names an agent of another worksite shows the list of this one.
  await page.goto("/#/channels/1?agents=ag_3");
  await expect(row(page, "kestrel")).toBeVisible();
  await expect(about(page)).toHaveCount(0);
});

test("the head of a channel's worksite opens the agent it is about beside the channel", async ({
  page,
  server,
}, { project }) => {
  fill(server);
  await page.goto("/#/channels/1");
  // In the list of channels the head is about the one stuck agent of the worksite, the Operator. On a phone it is
  // the channel's bar, which is about the Foreman.
  const target = project.name === "phone" ? "ag_2" : "ag_1";
  await page
    .getByRole("link", { name: /^Foreman/ })
    .filter({ visible: true })
    .first()
    .click();
  await expect(page).toHaveURL(new RegExp(`channels/1\\?agents=${target}$`));
  await expect(about(page)).toBeVisible();
  if (project.name === "phone") return;
  // Opened like this, it stays open on the way back to the list.
  await session(page, "kestrel").getByRole("link", { name: "Back" }).click();
  await expect(row(page, "kestrel")).toBeVisible();
});

test("a wide screen remembers the panel, for Channels and for the Board each", async ({
  page,
  server,
}, { project }) => {
  test.skip(project.name === "phone", "a phone starts without it");
  fill(server);
  const isOpen = async (open: boolean) => {
    await expect(toggle(page)).toHaveAttribute("aria-pressed", `${open}`);
    await expect(panel(page)).toHaveCount(open ? 1 : 0);
  };
  const visit = async (path: string, open: boolean) => {
    await page.goto(path);
    await page.reload();
    await isOpen(open);
  };
  await page.goto("/#/channels/1");
  await toggle(page).click();
  await visit("/#/board", false);
  await visit("/#/channels/1", true);
  await toggle(page).click();

  await page.goto("/#/board");
  await toggle(page).click();
  await visit("/#/channels/1", false);
  await visit("/#/board", true);
  await toggle(page).click();
  await visit("/#/board", false);
});

for (const [how, chosen] of [
  ["nothing chosen", {} as Record<string, string>],
  ["the largest of both", { "hopper:text": "larger", "hopper:spacing": "roomy" }],
] as const) {
  test(`the panel fits at every width with ${how}`, async ({ page, server }, { project }) => {
    test.skip(project.name === "phone", "the widths are set here");
    fill(server);
    await page.addInitScript((held) => {
      for (const [name, value] of Object.entries(held)) localStorage.setItem(name, value);
    }, chosen);
    for (const path of ["channels/1", "board"]) {
      for (const shows of ["list", "ag_1"]) {
        await page.goto(`/#/${path}?agents=${shows}`);
        // Linux's font is wider than a Mac's, so it is tried with a wide one.
        await addStyle(page, WIDE_FONT);
        await expect(panel(page).locator(".loading")).toHaveCount(0);
        for (const width of [320, 393, 768, 900, 1089, 1280]) {
          await page.setViewportSize({ width, height: 800 });
          const at = `${path} ${shows} at ${width} px`;
          await expectToFit(page, at);
          const over = await page.evaluate(
            () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
          );
          expect(over, `${at} scrolls sideways`).toBeLessThanOrEqual(0);
        }
      }
    }
  });
}

test("on a narrow window the list of channels gives way", async ({ page, server }, { project }) => {
  test.skip(project.name === "phone", "a phone is narrower still");
  await page.setViewportSize({ width: 900, height: 800 });
  fill(server);
  await page.goto("/#/channels/1");
  const list = page.getByRole("region", { name: "Conversations" });
  await expect(list).toBeVisible();
  await writing(page).fill("Half a sentence");
  await toggle(page).click();
  await expect(list).toBeHidden();
  const channel = await page.getByRole("region", { name: "#general" }).boundingBox();
  const beside = await panel(page).boundingBox();
  if (!channel || !beside) throw new Error("nothing was laid out");
  expect(channel.x + channel.width).toBeLessThanOrEqual(beside.x + 1);
  await expect(writing(page)).toBeVisible();
  await row(page, "kestrel").click();
  await expectToFit(page, "at 900");
  await close(page).click();
  await expect(list).toBeVisible();
  await expect(writing(page)).toHaveValue("Half a sentence");
});

test("on a phone it fills the screen, and the browser's way back closes it first", async ({
  page,
  server,
}, { project }) => {
  test.skip(project.name !== "phone", "only there does it cover the channel");
  fill(server);
  await page.goto("/#/channels");
  await page
    .getByRole("link", { name: /general/ })
    .first()
    .click();
  await writing(page).fill("Half a sentence");
  await toggle(page).click();
  const beside = await panel(page).boundingBox();
  expect(beside?.width).toBe(page.viewportSize()?.width);
  await row(page, "kestrel").click();
  await expect(about(page)).toBeVisible();

  await page.goBack();
  await expect(row(page, "Foreman")).toBeVisible();
  await expect(about(page)).toHaveCount(0);
  await page.goBack();
  await expect(panel(page)).toHaveCount(0);
  await expect(writing(page)).toHaveValue("Half a sentence");

  // What its own buttons closed, the way back does not open again.
  await toggle(page).click();
  await row(page, "kestrel").click();
  await session(page, "kestrel").getByRole("link", { name: "Back" }).click();
  await row(page, "kestrel").click();
  await close(page).click();
  await expect(panel(page)).toHaveCount(0);
  await expect(writing(page)).toBeVisible();
  await page.goBack();
  await expect(page).toHaveURL(/#\/channels$/);

  // It starts closed, also after it was open.
  await page.goto("/#/channels/1");
  await expect(toggle(page)).toBeVisible();
  await expect(panel(page)).toHaveCount(0);
});

test("the Board has the panel of its worksite, or of all of them", async ({ page, server }, {
  project,
}) => {
  const phone = project.name === "phone";
  fill(server);
  await page.goto("/#/board");
  await expect(toggle(page)).toContainText("2");
  await toggle(page).click();
  await expect(row(page, "kestrel")).toBeVisible();
  await expect(row(page, "heron")).toBeVisible();
  await expectToFit(page, "the panel on the Board");
  await close(page).click();

  await page.getByRole("combobox", { name: "Worksite" }).selectOption(REPO);
  await expect(toggle(page)).toContainText("1");
  await toggle(page).click();
  await expect(row(page, "kestrel")).toBeVisible();
  await expect(row(page, "heron")).toHaveCount(0);
  await row(page, "kestrel").click();
  await expect(page).toHaveURL(/#\/board\?worksite=%2Fwork%2Frepo&agents=ag_1$/);
  await page.reload();
  await expect(about(page)).toBeVisible();

  await about(page).getByText("Tickets and working copy").click();
  await about(page).getByRole("link", { name: "#1 Keep the basket" }).click();
  await expect(page.getByRole("region", { name: "#1 Keep the basket" })).toBeVisible();
  await expect(panel(page)).toBeHidden();
  await closeTicket(page, phone);
  await expect(about(page)).toBeVisible();

  if (phone) {
    await page.goBack();
    await expect(page.getByRole("region", { name: "#1 Keep the basket" })).toBeVisible();
    return;
  }
  await page.setViewportSize({ width: 900, height: 800 });
  await expectToFit(page, "at 900");
});

test("on a phone, the way back leads to the list also from the first page of a tab", async ({
  context,
  server,
}, { project }) => {
  test.skip(project.name !== "phone", "only there is the way back the browser's own");
  fill(server);
  for (const leave of [(tab: Page) => tab.goBack(), (tab: Page) => close(tab).click()]) {
    const tab = await context.newPage();
    const foreman = tab.getByRole("link", { name: /^Foreman · / }).filter({ visible: true });
    await tab.goto("/#/channels/1");
    await toggle(tab).click();
    await expect(row(tab, "kestrel")).toBeVisible();
    await leave(tab);
    await expect(panel(tab)).toHaveCount(0);
    await foreman.click();
    await session(tab, "Foreman").getByRole("link", { name: "Back" }).click();
    await expect(row(tab, "kestrel")).toBeVisible();
    await expect(tab).toHaveURL(/#\/channels\/1\?agents=list$/);
    await close(tab).click();
    await expect(writing(tab)).toBeVisible();
    await tab.close();
  }
});

test("a link to the page that is open leaves what lies behind it as it was", async ({ page }) => {
  await page.goto("/#/channels");
  const behind = () => page.evaluate(() => history.state);
  await expect.poll(behind).toEqual([]);
  await page.getByRole("link", { name: "Channels", exact: true }).click();
  await expect.poll(behind).toEqual([]);
});

test("on a phone the channel's name stays whole beside the toggle", async ({ page, server }, {
  project,
}) => {
  test.skip(project.name !== "phone", "a wider screen has room");
  const { design } = fill(server);
  const longer = server.workspace.addChannel(REPO, "release-notes");
  server.workspace.setState("ag_2", { state: "working" });
  const names = [
    [1, "#general"],
    [design, "#design"],
    [longer, "#release-notes"],
  ] as const;
  const whole = async (which: readonly (typeof names)[number][], what: string) => {
    for (const [id, channel] of which) {
      await page.goto(`/#/channels/${id}`);
      await addStyle(page, WIDE_FONT);
      await expect(toggle(page)).toContainText("1");
      const name = page.getByRole("heading", { name: channel });
      const cut = await name.evaluate((heading) => heading.scrollWidth - heading.clientWidth);
      expect(cut, `${channel} ${what}`).toBeLessThanOrEqual(0);
    }
  };
  const widths = async (how: string, narrowest: number = names.length) => {
    for (const width of [393, 384, 360, 320]) {
      await page.setViewportSize({ width, height: 700 });
      await whole(
        names.slice(0, width === 320 ? narrowest : names.length),
        `at ${width} px, ${how}`,
      );
    }
  };
  await widths("nothing chosen");
  // Where the names have the room beside them, the bar stays one row.
  await page.goto("/#/channels/1");
  // The page of the last channel stays up for a moment after the address changes, and the bar gets
  // what stands in it one answer at a time.
  await expect(page.getByRole("heading", { name: "#general" })).toBeVisible();
  await expect(toggle(page)).toContainText("1");
  await expect(page.getByRole("link", { name: "Foreman · Working" })).toBeVisible();
  // At 320 pixels the two toggles have no room beside the name, and stand under it.
  for (const width of [360, 393, 430]) {
    await page.setViewportSize({ width, height: 700 });
    const bar = await page.locator(".page-head").first().boundingBox();
    expect(bar?.height, `at ${width} px`).toBeLessThan(70);
  }
  await page.addInitScript(() => {
    localStorage.setItem("hopper:text", "larger");
    localStorage.setItem("hopper:spacing", "roomy");
  });
  await page.reload();
  // There a long name has a row to itself but for the way back and the tile, and may still be cut.
  await widths("the largest of both", 2);
  // Narrow or not, a screen reader hears the words.
  await expect(page.getByRole("button", { name: "Agents 1 waiting for you" })).toBeVisible();
  await expect(page.getByRole("link", { name: "Foreman · Working" })).toBeVisible();
});

const unreadOnChannels = (page: Page) =>
  page.getByRole("navigation", { name: "Sections" }).getByRole("link", { name: /^Channels/ });

/** Waits until #general shows a post, and then as long as it takes to mark it as read if it were. */
async function holds(page: Page, text: string) {
  // By its class: a covered channel is out of the reach of a screen reader too.
  await expect(page.locator(".channels-split > .split .post-list")).toContainText(text);
  await page.waitForTimeout(500);
}

async function arrives(page: Page, server: StandIn, text: string) {
  server.workspace.post(1, text, FOREMAN);
  await holds(page, text);
}

const read = (server: StandIn) => {
  const general = server.workspace.conversations.find(({ id }) => id === 1);
  return general?.read_through === general?.posts.at(-1)?.id;
};

test("what arrives under the panel or a ticket on a phone is not read until it is seen", async ({
  page,
  server,
}, { project }) => {
  test.skip(project.name !== "phone", "a wider screen shows the channel beside them");
  fill(server);
  await page.goto("/#/channels/1");
  await expect.poll(() => server.feeds.size).toBe(1);

  await page
    .getByRole("link", { name: /^Foreman · / })
    .filter({ visible: true })
    .click();
  await expect(about(page)).toBeVisible();
  await arrives(page, server, "News under the panel.");
  await expect(unreadOnChannels(page)).toContainText("1");
  expect(read(server)).toBe(false);
  await close(page).click();
  await expect(unreadOnChannels(page)).toHaveText("Channels");
  await expect.poll(() => read(server)).toBe(true);

  await page.goto("/#/channels/1?ticket=1&worksite=%2Fwork%2Frepo");
  await expect(page.getByRole("region", { name: "#1 Keep the basket" })).toBeVisible();
  await arrives(page, server, "News under the ticket.");
  await expect(unreadOnChannels(page)).toContainText("1");
  expect(read(server)).toBe(false);
  await closeTicket(page, true);
  await expect.poll(() => read(server)).toBe(true);

  // Also when the panel is there from the start, before the worksite of the channel is known.
  // Posted while no page is open: one that still showed the channel would rightly read it.
  await page.goto("about:blank");
  server.workspace.post(1, "News before a visit.", FOREMAN);
  await page.goto("/#/channels/1?agents=list");
  await expect(row(page, "kestrel")).toBeVisible();
  await holds(page, "News before a visit.");
  await expect(unreadOnChannels(page)).toContainText("1");
  expect(read(server)).toBe(false);
});

test("beside the panel on a wide screen, what arrives is read", async ({ page, server }, {
  project,
}) => {
  test.skip(project.name === "phone", "there the panel covers the channel");
  fill(server);
  await page.goto("/#/channels/1");
  await expect.poll(() => server.feeds.size).toBe(1);
  await toggle(page).click();
  await row(page, "kestrel").click();
  await arrives(page, server, "News beside the panel.");
  await expect.poll(() => read(server)).toBe(true);
});

/** What lies on top of the channel has all of the screen above the sections: nothing under it shows or can be tapped. */
const underneath = (page: Page) =>
  page.evaluate(() => {
    const above = document.querySelector(".sections")?.getBoundingClientRect().top ?? innerHeight;
    const found = new Set<string>();
    for (let x = 2; x < innerWidth; x += 8) {
      for (let y = 2; y < above; y += 8) {
        const at = document.elementFromPoint(x, y);
        if (at && !at.closest(".beside")) found.add(at.outerHTML.slice(0, 80));
      }
    }
    return [...found];
  });

test("on a phone nothing of a covered channel shows, takes a tap or is reached by keyboard", async ({
  page,
  server,
}, { project }) => {
  test.skip(project.name !== "phone", "a wider screen shows the channel beside them");
  fill(server);
  for (let number = 1; number <= 40; number += 1) {
    server.workspace.post(1, `Post ${number} about #1.`, FOREMAN);
  }
  // All read, so that the channel opens at its end.
  const general = server.workspace.conversations.find(({ id }) => id === 1);
  if (general) general.read_through = general.posts.at(-1)?.id ?? 0;
  const channel = page.locator(".channels-split > .split");
  const newest = channel.locator(".to-newest button");
  const scrolled = () => channel.locator(".from-the-end").evaluate((all) => all.scrollTop);
  const covered = async (what: string) => {
    await expect(newest, what).toBeHidden();
    expect(await underneath(page), what).toEqual([]);
    for (let press = 0; press < 30; press += 1) {
      await page.keyboard.press("Tab");
      const within = await channel.evaluate((all) => all.contains(document.activeElement));
      expect(within, `${what}, by keyboard`).toBe(false);
    }
  };
  await page.goto("/#/channels/1");
  await expect.poll(() => server.feeds.size).toBe(1);
  await expect.poll(() => read(server)).toBe(true);

  // At the end of the channel, where no button is offered.
  await channel.getByRole("link", { name: "#1" }).last().click();
  await expect(page.getByRole("region", { name: "#1 Keep the basket" })).toBeVisible();
  await arrives(page, server, "News under the ticket.");
  await expect(newest).toHaveCount(0);
  await covered("under a ticket");
  await closeTicket(page, true);
  await page
    .getByRole("link", { name: /^Foreman · / })
    .filter({ visible: true })
    .click();
  await arrives(page, server, "News under the panel.");
  await expect(newest).toHaveCount(0);
  await covered("under a session");
  await session(page, "Foreman").getByRole("link", { name: "Back" }).click();
  await covered("under the list of agents");
  await close(page).click();
  await expect(newest).toHaveCount(0);
  await expect.poll(() => read(server)).toBe(true);

  // Further up, where the button is offered: it goes under with the rest, and comes back with the place.
  await channel.getByText("Post 20 about").scrollIntoViewIfNeeded();
  await expect(newest).toBeVisible();
  const left = await scrolled();
  await toggle(page).click();
  await covered("under the list, read further up");
  await close(page).click();
  await expect(newest).toBeVisible();
  expect(await scrolled()).toBe(left);
});
