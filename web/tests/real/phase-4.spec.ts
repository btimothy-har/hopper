import { execFile } from "node:child_process";
import { promisify } from "node:util";
import { addWorksite, CORE, comment, expect, type Page, tell, test, write } from "./hopper";

type Step = { call: { tool: string; arguments: object } } | { write: string };
const call = (tool: string, args: object): Step => ({ call: { tool, arguments: args } });
/** The words of a post that make the fake engine do these steps, and then say something. */
const play = (steps: Step[], say?: string) => `PLAY ${JSON.stringify({ steps, say })}`;

const git = async (cwd: string, ...args: string[]) => {
  const who = ["-c", "user.name=T", "-c", "user.email=t@example.net"];
  return (await promisify(execFile)("git", [...who, ...args], { cwd })).stdout.trim();
};
const about = (page: Page) => page.getByRole("region", { name: "About this agent" });
const openAgent = async (page: Page, name: string) => {
  await page.goto("/#/agents");
  await page.getByRole("link", { name: new RegExp(`^${name}`) }).click();
};

test.use({ agents: "in a core" });
test.skip(!CORE, "HOPPER_TEST_CORE does not name a program that keeps terminals");

test("one ticket goes from filed to merged, and the person answers in the browser", async ({
  page,
  hopper,
}) => {
  const repository = await hopper.repository();
  const ticket = `/#/tickets/1?worksite=${encodeURIComponent(repository)}`;
  await addWorksite(page, hopper, repository);
  await write(page, "Is anybody there?");
  await openAgent(page, "Foreman");
  await expect(about(page)).toContainText(/Idle|Done/, { timeout: 30_000 });

  const claims = play([call("act_on_ticket", { number: 1, action: "claim" })]);
  await tell(
    page,
    "Foreman",
    play([
      call("file_ticket", { title: "Show the queue", body: "Nobody can see it." }),
      call("act_on_ticket", { number: 1, action: "promote" }),
      call("open_job", { job: "kestrel" }),
      call("assign_ticket", { number: 1, job: "kestrel", note: claims, blueprint: "not_needed" }),
    ]),
  );

  await page.goto("/#/agents");
  await expect(page.getByRole("link", { name: /^kestrel #1/ })).toBeVisible({ timeout: 30_000 });
  await openAgent(page, "kestrel");
  await about(page).getByText("Tickets and working copy").click();
  const copy = about(page).locator("dd code");
  const branch = await copy.nth(0).innerText();
  const folder = await copy.nth(1).innerText();
  // What the person says on a ticket reaches the Operator that holds it.
  await page.goto(ticket);
  await comment(
    page,
    play([
      { write: `${folder}/queue.txt` },
      call("act_on_ticket", { number: 1, action: "finish", text: "It is done." }),
    ]),
  );
  await expect(page.getByRole("list", { name: "Posts" })).toContainText("kestrel finished it", {
    timeout: 30_000,
  });
  await openAgent(page, "kestrel");
  await expect(about(page)).toContainText(/Idle|Done/, { timeout: 30_000 });
  // The Foreman is told only how many updates wait, and the fake engine follows nothing but a script.
  const question = { channel: "general", text: "It is done. Shall I merge it?" };
  await tell(page, "Foreman", play([call("post", question)]));
  await page.goto("/#/channels");
  const general = page.getByRole("link", { name: /general/ });
  await expect(general).toContainText("1 unread", { timeout: 30_000 });
  await general.click();
  await expect(page.getByRole("list", { name: "Posts" })).toContainText("Shall I merge it?");
  await write(page, "Yes, merge it.");
  const note = call("write_note", { text: "The person merges on a yes.", standing_rule: true });
  await tell(page, "Foreman", play([call("read_posts", {}), note]));
  await openAgent(page, "Foreman");
  // What it read is folded into its call.
  await expect(page.getByRole("list", { name: "Session", exact: true })).toContainText(
    "Yes, merge it.",
    { timeout: 30_000 },
  );

  // The fake engine has no shell, so the test does here what an Operator does with git.
  await git(folder, "add", "queue.txt");
  await git(folder, "commit", "-q", "-m", "Show the queue");
  await git(repository, "merge", "-q", "--no-ff", "-m", "Merge the queue", branch);

  await tell(
    page,
    "Foreman",
    play([
      call("act_on_ticket", { number: 1, action: "close", reason: "merged" }),
      call("close_job", { job: "kestrel" }),
    ]),
  );
  // A phone shows the list only while no agent is open.
  await page.goto("/#/agents");
  await expect(page.getByRole("link", { name: /^Foreman/ })).toBeVisible();
  await expect(page.getByRole("link", { name: /^kestrel/ })).toHaveCount(0, { timeout: 30_000 });
  await openAgent(page, "Foreman");
  await page.getByRole("button", { name: "Notes" }).click();
  await expect(page.getByRole("list", { name: "Notes" })).toContainText("merges on a yes");
  await page.goto(ticket);
  const facts = page.getByRole("complementary", { name: "About this ticket" });
  await expect(facts).toContainText("ClosedMerged");
  await expect(page.getByRole("list", { name: "Posts" })).toContainText("kestrel claimed it");
  expect(await git(repository, "ls-files")).toContain("queue.txt");
});
