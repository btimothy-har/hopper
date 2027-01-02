import { execFile } from "node:child_process";
import { mkdir, writeFile } from "node:fs/promises";
import { dirname, join } from "node:path";
import { promisify } from "node:util";
import { readSample, sampleFolder } from "../prototype/walkthroughs";
import { addWorksite, CORE, call, expect, type Page, play, tell, test, write } from "./hopper";

const SAMPLE = "sales-pipeline";

const field = (page: Page) => page.getByRole("textbox", { name: /^Comment on / });
const comment = (page: Page, number: number) =>
  page.getByRole("article", { name: `Comment ${number}` });

async function keep(page: Page, words: string) {
  await field(page).fill(words);
  await page.getByRole("button", { name: "Save" }).click();
  await expect(field(page)).toHaveCount(0);
}

/** Writes the files that the sample is about, as they were before its change or as they are now. */
async function writeFiles(folder: string, at: "before" | "now") {
  const other = at === "before" ? "+" : "-";
  for (const { path, parts } of readSample(SAMPLE).changes ?? []) {
    const lines = parts.flatMap((part) => part.lines).filter((line) => !line.startsWith(other));
    if (lines.length === 0) continue;
    await mkdir(dirname(join(folder, path)), { recursive: true });
    await writeFile(join(folder, path), lines.map((line) => `${line.slice(1)}\n`).join(""));
  }
}

async function git(cwd: string, ...args: string[]): Promise<string> {
  const who = ["-c", "user.name=T", "-c", "user.email=t@example.net"];
  return (await promisify(execFile)("git", [...who, ...args], { cwd })).stdout;
}

test.use({ agents: "in a core" });
test.skip(!CORE, "HOPPER_TEST_CORE does not name a program that keeps terminals");

test("a walkthrough is read, commented on and sent, and its agent answers at the comment", async ({
  page,
  hopper,
  browser,
}) => {
  const repository = await hopper.repository();
  await writeFiles(repository, "before");
  await git(repository, "add", "-A");
  await git(repository, "commit", "-q", "-m", "before");
  await addWorksite(page, hopper, repository);
  await write(page, "Is anybody there?");
  await page.goto("/#/agents");
  await expect(page.getByRole("link", { name: /^Foreman/ })).toBeVisible({ timeout: 30_000 });
  const claims = play([call("act_on_ticket", { number: 1, action: "claim" })]);
  await tell(
    page,
    "Foreman",
    play([
      call("file_ticket", { title: "Count each sale once", body: "Two days are wrong." }),
      call("act_on_ticket", { number: 1, action: "promote" }),
      call("open_job", { job: "kestrel" }),
      call("assign_ticket", { number: 1, job: "kestrel", note: claims, blueprint: "not_needed" }),
    ]),
  );
  await expect(page.getByRole("link", { name: /^kestrel #1/ })).toBeVisible({ timeout: 30_000 });
  // Git names the repository's own folder first, and then the copy that the Operator works in.
  const folders = await git(repository, "worktree", "list", "--porcelain");
  const copy = [...folders.matchAll(/^worktree (.*)$/gm)][1]?.[1];
  if (!copy) throw new Error("the Operator has no working copy");
  await writeFiles(copy, "now");
  await tell(
    page,
    "kestrel",
    play([call("make_walkthrough", { ticket: 1, folder: sampleFolder(SAMPLE) })]),
  );

  await page.goto("/#/walkthroughs");
  await page.getByRole("searchbox").fill("sale");
  await page.locator(".walkthroughs").getByRole("link", { name: /^W1/ }).click();
  const title = page.locator(".stops").getByRole("heading", { level: 2 });
  await expect(title).toHaveText("Two days were wrong");
  await page.getByRole("cell", { name: "56050.49" }).first().click();
  await keep(page, "Is this from the tills?");

  const foot = page.locator(".stops-foot");
  for (const next of ["One step more", "Where it is"]) {
    await foot.getByRole("link", { name: "Next" }).click();
    await expect(title).toHaveText(next);
  }
  await page.locator(".line.added").first().click();
  await keep(page, "Why here?");

  // It is in another browser before anything was sent.
  const other = await (await browser.newContext({ baseURL: hopper.url })).newPage();
  await other.goto(await hopper.run("link"));
  await expect(other.getByRole("link", { name: "Board" })).toBeVisible();
  await other.goto(page.url());
  await expect(comment(other, 2)).toContainText("Why here?");

  await page.getByRole("button", { name: "Comments 2 not sent" }).click();
  await page.getByRole("button", { name: "Send 2 comments" }).click();
  await expect(page.getByRole("region", { name: "Sent" }).getByRole("article")).toHaveCount(2);
  await expect(comment(other, 2)).not.toContainText("Not sent");
  await other.context().close();

  await tell(
    page,
    "kestrel",
    play([call("comment_on_walkthrough", { number: 1, answers: 1, text: "From the tills, yes." })]),
  );
  await expect(page.locator(".sections a", { hasText: "Walk" })).toHaveText("Walkthroughs1 unread");
  await page.getByRole("button", { name: "Comments 1 new" }).click();
  await page.getByRole("link", { name: /^Stop 1, .*9 Jan/ }).click();
  await expect(title).toHaveText("Two days were wrong");
  await expect(comment(page, 1)).toBeInViewport();
  await expect(comment(page, 1)).toContainText("From the tills, yes.");
  await expect(page.getByRole("button", { name: "Comments", exact: true })).toBeVisible();

  // The ticket says that there were comments.
  await page.getByRole("link", { name: "#1", exact: true }).click();
  await expect(page.getByText(/^Comments 1 and 2 on/)).toBeVisible();
});
