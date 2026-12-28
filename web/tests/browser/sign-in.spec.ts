import { expect, test } from "./stand";

const heading = { level: 1 } as const;

test.describe("a browser that is not signed in", () => {
  test.use({ signedIn: false });

  test("is told how to sign in, and a good link opens the app", async ({ page }) => {
    await page.goto("/");
    await expect(page.getByRole("heading", heading)).toHaveText("Sign in to Hopper");
    await expect(page.getByRole("alert")).toHaveCount(0);
    await page.goto("/sign-in#t=good");
    await expect(page.getByRole("heading", heading)).toHaveText("Board");
  });

  test("types a code, hears that a wrong one does not work, and gets in with the right one", async ({
    page,
  }) => {
    await page.goto("/");
    await expect(page.getByText("run hopper code")).toBeVisible();
    const field = page.getByLabel("Code");
    await expect(field).toHaveAttribute("inputmode", "numeric");
    await field.pressSequentially("543210");
    await page.getByRole("button", { name: "Sign in" }).click();
    await expect(page.getByRole("alert")).toContainText("wrong, used or too old");
    const wide = await page.evaluate(
      () =>
        [...document.querySelectorAll("main, main *")].filter(
          (part) => part.getBoundingClientRect().right > window.innerWidth,
        ).length,
    );
    expect(wide, "parts that reach past the screen").toBe(0);
    await field.fill("");
    await field.pressSequentially("012345");
    await field.press("Enter");
    await expect(page.getByRole("heading", heading)).toHaveText("Board");
  });

  test("pastes a code with a space in it", async ({ page }) => {
    await page.goto("/");
    await page.getByLabel("Code").evaluate((field: HTMLInputElement) => {
      field.focus();
      document.execCommand("insertText", false, " 012 345 ");
    });
    await page.getByRole("button", { name: "Sign in" }).click();
    await expect(page.getByRole("heading", heading)).toHaveText("Board");
  });

  test("hears that a link did not work, once", async ({ page }) => {
    await page.goto("/sign-in#t=used");
    await expect(page.getByRole("alert")).toContainText("used already or is too old");
    await expect(page).not.toHaveURL(/sign-in/);
    await page.reload();
    await expect(page.getByRole("heading", heading)).toBeVisible();
    await expect(page.getByRole("alert")).toHaveCount(0);
  });

  test("is let in once the link was opened in another tab", async ({ page, context }) => {
    await page.goto("/");
    const check = page.getByRole("button", { name: "I have opened the link" });
    await check.click();
    await expect(page.getByRole("status")).toHaveText("This browser is not signed in yet.");
    await (await context.newPage()).goto("/sign-in#t=good");
    await check.click();
    await expect(page.getByRole("heading", heading)).toHaveText("Board");
  });
});

test("a link that did not work says nothing to a browser that is signed in, also later", async ({
  page,
  server,
}) => {
  await page.goto("/sign-in#t=used");
  await expect(page.getByRole("heading", heading)).toHaveText("Board");
  await expect.poll(() => server.feeds.size).toBe(1);
  server.endSessions();
  await expect(page.getByRole("heading", heading)).toHaveText("Sign in to Hopper");
  await expect(page.getByRole("alert")).toHaveCount(0);
});

test("when the sign-in ends, every tab asks for a new one", async ({ page, context, server }) => {
  const other = await context.newPage();
  await page.goto("/");
  await other.goto("/");
  for (const tab of [page, other]) {
    await expect(tab.getByRole("heading", heading)).toHaveText("Board");
  }
  await expect.poll(() => server.feeds.size).toBe(1);
  server.endSessions();
  for (const tab of [page, other]) {
    await expect(tab.getByRole("heading", heading)).toHaveText("Sign in to Hopper");
  }
});

test("says when the server is gone, and carries on when it is back", async ({ page, server }) => {
  await page.goto("/");
  await expect.poll(() => server.feeds.size).toBe(1);
  await server.stop();
  await expect(page.getByRole("status")).toContainText("Connection lost");
  await server.start();
  await expect(page.getByRole("status")).toHaveCount(0);
  await expect(page.getByRole("heading", heading)).toHaveText("Board");
});

test("two tabs share one feed, and the second takes over when the first closes", async ({
  page,
  context,
  server,
}) => {
  await page.goto("/");
  await expect.poll(() => server.feeds.size).toBe(1);
  const other = await context.newPage();
  await other.goto("/");
  await expect(other.getByRole("heading", heading)).toHaveText("Board");
  // Longer than a new tab waits before it would connect by itself.
  await other.waitForTimeout(500);
  const feeds = () => server.calls.filter((call) => call === "GET /api/v1/changes").length;
  expect(feeds()).toBe(1);
  await page.close();
  await expect.poll(feeds).toBe(2);
  await expect.poll(() => server.feeds.size).toBe(1);
});
