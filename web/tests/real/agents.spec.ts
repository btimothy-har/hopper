import {
  cp,
  mkdir,
  mkdtemp,
  readdir,
  readFile,
  realpath,
  rename,
  rm,
  writeFile,
} from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import type { AgentsResponse } from "../../src/wire";
import {
  addWorksite,
  ask,
  CORE,
  expect,
  type Hopper,
  type Page,
  tell,
  test,
  write,
} from "./hopper";

const heading = (page: Page) => page.getByRole("heading", { level: 1 }).last();
const about = (page: Page) => page.getByRole("region", { name: "About this agent" });
const session = (page: Page) => page.getByRole("list", { name: "Session", exact: true });
const dialog = (page: Page) => page.getByRole("dialog");

/** Signs in, adds a repository, and has a Foreman and a Job in it. The Job's page is open then. */
async function openBoth(page: Page, hopper: Hopper) {
  const repository = await hopper.repository();
  await addWorksite(page, hopper, repository);
  await write(page, "Is anybody there?");
  await expect.poll(async () => (await ask<AgentsResponse>(page, "agents")).agents.length).toBe(1);
  // A Job is the Foreman's to open, so the app has no button for one.
  await ask(page, "jobs", { worksite: repository, name: "kestrel" });
  await page.goto("/#/agents");
  await page.getByRole("link", { name: /^kestrel/ }).click();
  await expect(heading(page)).toHaveText("kestrel");
  return repository;
}

const play = (script: { steps?: unknown[]; say?: string }) => `PLAY ${JSON.stringify(script)}`;

/** A person whose login shell finds a program that keeps terminals. It is a stand-in that writes down each call. */
interface Person {
  home: string;
  calls(): Promise<string>;
}

const atAPersons = test.extend<{ person: Person }>({
  person: async ({ agents: _ }, use) => {
    const folder = await realpath(await mkdtemp(join(tmpdir(), "hopper-person-")));
    const home = join(folder, "home");
    await mkdir(home);
    const tools = join(folder, "tools");
    await cp(join(import.meta.dirname, "../../../crates/host/rig/stand-in"), tools, {
      recursive: true,
    });
    await writeFile(join(home, ".profile"), `PATH="${tools}:$PATH"\n`);
    const { HOME, SHELL } = process.env;
    Object.assign(process.env, { HOME: home, SHELL: "/bin/sh" });
    try {
      await use({ home, calls: () => readFile(join(tools, "called"), "utf8").catch(() => "") });
    } finally {
      Object.assign(process.env, { HOME, SHELL });
      await rm(folder, { recursive: true, force: true });
    }
  },
  // The person is there before Hopper starts.
  hopper: async ({ person: _, hopper }, use) => use(hopper),
});

test.describe("on a machine without terminals", () => {
  atAPersons.use({ agents: "without a core" });

  atAPersons(
    "agents say why they do not run, and what is asked of them is refused in words",
    async ({ page, person, hopper }) => {
      await openBoth(page, hopper);
      await expect(about(page)).toContainText("does not run and did not start", {
        timeout: 20_000,
      });
      await expect(about(page)).toContainText("Not running");
      await about(page).getByText("Tickets and working copy").click();
      await expect(about(page)).toContainText(/Branch\s*job\/\d/);
      await about(page).getByRole("button", { name: "Restart" }).click();
      await dialog(page).getByRole("button", { name: "Restart" }).click();
      await expect(about(page)).toContainText("Starting");
      await expect(about(page)).toContainText("does not run and did not start", {
        timeout: 20_000,
      });
      await page.getByRole("button", { name: "Terminal" }).click();
      await expect(page.getByRole("alert")).toContainText("has no terminal yet");

      // Nothing of this reached the person who runs the tests.
      expect(await person.calls()).toBe("");
      expect(await readdir(person.home, { recursive: true })).toEqual([".profile"]);
      await expect(hopper.own()).rejects.toThrow("this test has no core");
    },
  );
});

test.describe("in a real core", () => {
  test.use({ agents: "in a core" });
  test.skip(!CORE, "HOPPER_TEST_CORE does not name a program that keeps terminals");

  test("a message brings a Foreman online, which then reads it, also when it was closed since", async ({
    page,
    hopper,
  }) => {
    await addWorksite(page, hopper, await hopper.repository());
    await page.goto("/#/channels");
    const site = page.getByRole("region", { name: "repo", exact: true });
    await expect(site).toContainText("Offline");

    const posts = page.getByRole("list", { name: "Posts" });
    const answers = async (question: string, text: string) => {
      const read = { tool: "read_posts", arguments: {} };
      const post = { tool: "post", arguments: { channel: "general", text } };
      // It is told that something waits before anybody else says a word to it.
      await page.goto("/#/agents");
      await page.getByRole("link", { name: /^Foreman/ }).click();
      await expect(session(page)).toContainText("1 from the person", { timeout: 30_000 });
      await tell(page, "Foreman", play({ steps: [{ call: read }, { call: post }] }));
      await page.goto("/#/channels");
      await page.getByRole("link", { name: /general/ }).click();
      await expect(posts).toContainText(text, { timeout: 30_000 });
      const asked = posts.getByRole("listitem").filter({ hasText: question });
      await expect(asked.getByRole("img", { name: /^Seen by Foreman/ })).toBeVisible();
    };

    await write(page, "What is left?");
    await answers("What is left?", "Nothing.");

    await page.goto("/#/agents");
    await page.getByRole("link", { name: /^Foreman/ }).click();
    await about(page).getByRole("button", { name: "Close" }).click();
    await dialog(page).getByRole("button", { name: "Close" }).click();
    await expect(dialog(page)).toHaveCount(0, { timeout: 30_000 });
    await page.goto("/#/channels");
    await expect(site).toContainText("Offline");
    await write(page, "And now?");
    await answers("And now?", "Still nothing.");
  });

  test("a job takes a post, outlives a killed server, is stopped, restarts and closes", async ({
    page,
    hopper,
  }) => {
    await openBoth(page, hopper);
    await expect(about(page)).toContainText(/Idle|Done/, { timeout: 30_000 });
    await tell(page, "kestrel", play({ say: "All quiet here." }));
    await expect(session(page)).toContainText("All quiet here.");

    await hopper.stop("SIGKILL");
    await hopper.start();
    await expect(page.getByText("Connection lost")).toHaveCount(0, { timeout: 15_000 });
    await tell(page, "kestrel", play({ say: "Still here." }));
    await expect(session(page)).toContainText("Still here.");
    await page.getByRole("button", { name: "Terminal" }).click();
    await expect(page.getByRole("region", { name: "Terminal screen" })).not.toBeEmpty();
    await page.getByRole("button", { name: "Press Up" }).click();
    await expect(page.getByRole("alert")).toHaveCount(0);
    await page.getByRole("button", { name: "Session" }).click();

    await tell(page, "kestrel", play({ steps: [{ wait: 60_000 }], say: "Never said." }));
    await expect(about(page).getByText("Working", { exact: true })).toBeVisible();
    await about(page).getByRole("button", { name: "Stop" }).click();
    await expect(about(page)).toContainText("You stopped it.", { timeout: 30_000 });
    // It reads this once it is started again.
    await tell(page, "kestrel", play({ say: "Back again." }));
    await expect(about(page)).toContainText("You stopped it.");

    await about(page).getByRole("button", { name: "Restart" }).click();
    await dialog(page).getByRole("button", { name: "Restart" }).click();
    await expect(dialog(page)).toHaveCount(0);
    await expect(session(page)).toContainText("Still here.");
    await expect(session(page)).toContainText("Back again.", { timeout: 30_000 });

    await about(page).getByRole("button", { name: "Close" }).click();
    await dialog(page).getByRole("button", { name: "Close" }).click();
    await expect(dialog(page)).toHaveCount(0, { timeout: 30_000 });
    await expect(about(page)).toContainText("Closed");
  });

  test("a repository that was renamed is found again, and its agents go on in it", async ({
    page,
    hopper,
  }) => {
    const old = await openBoth(page, hopper);
    await expect(about(page)).toContainText(/Idle|Done/, { timeout: 30_000 });
    await tell(page, "kestrel", play({ say: "Before the move." }));
    await expect(session(page)).toContainText("Before the move.");
    await ask(page, "tickets", { worksite: old, title: "Kept ticket", body: "Do it.", labels: [] });
    const renamed = `${old}-renamed`;
    await rename(old, renamed);

    await page.goto("/#/agents");
    await page.getByRole("link", { name: /^Foreman/ }).click();
    await expect(about(page)).toContainText(`${old}, is not there`);
    await about(page).getByRole("link", { name: "Settings, under Worksites" }).click();
    await page.getByRole("button", { name: "Edit: repo" }).click();
    await dialog(page)
      .getByRole("textbox", { name: /^Folder The/ })
      .fill(renamed);
    await dialog(page).getByRole("button", { name: "Next" }).click();
    // The second step lies over the dialog that it came from.
    const sure = page.getByRole("dialog", { name: "Change the folder of repo" });
    await expect(sure).toContainText("This is the same repository.");
    await expect(sure).toContainText("This restarts the Foreman and kestrel once.");
    await sure.getByRole("button", { name: "Change the folder" }).click();
    await expect(dialog(page)).toHaveCount(0, { timeout: 30_000 });
    await expect(page.getByRole("region", { name: "repo", exact: true })).toContainText(renamed);

    await page.goto(`/#/tickets/1?alone=1&worksite=${encodeURIComponent(old)}`);
    await expect(page.getByRole("heading", { name: /Kept ticket/ })).toBeVisible();
    await tell(page, "kestrel", play({ say: "After the move." }));
    await page.goto("/#/agents");
    await page.getByRole("link", { name: /^kestrel/ }).click();
    await expect(session(page)).toContainText("Before the move.");
    await expect(session(page)).toContainText("After the move.", { timeout: 30_000 });
  });
});
