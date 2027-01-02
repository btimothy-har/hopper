import { addWorksite, expect, type Page, test } from "./hopper";

const field = (page: Page) => page.getByRole("textbox", { name: /^Comment on / });
const comment = (page: Page, number: number) =>
  page.getByRole("article", { name: `Comment ${number}` });

async function keep(page: Page, words: string) {
  await field(page).fill(words);
  await page.getByRole("button", { name: "Keep" }).click();
  await expect(field(page)).toHaveCount(0);
}

test("a walkthrough is read, commented on and sent, and its agent answers at the comment", async ({
  page,
  hopper,
  browser,
}) => {
  await addWorksite(page, hopper, await hopper.repository());
  await page.goto("/#/file");
  await page.getByLabel("Title").fill("Count each sale once");
  await page.getByLabel(/^Text/).fill("Two days are wrong.");
  await page.getByRole("button", { name: "File it" }).click();
  await expect(page.getByRole("heading", { name: /Count each sale once/ })).toBeVisible();
  await hopper.walk("sales-pipeline");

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

  // It was written into the store behind the server's back, so the page does not hear of it by itself.
  await hopper.answer(1, "From the tills, yes.");
  await page.reload();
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
