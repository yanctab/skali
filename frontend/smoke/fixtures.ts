import { expect, test as base, type Page } from "@playwright/test";

export { expect, type Locator, type Page } from "@playwright/test";

/**
 * Playwright's `test`, with every request of the browser sent by Node instead.
 * Chromium fails requests under way with net::ERR_NETWORK_CHANGED when the
 * host's network changes, which other sessions' docker runs cause on a shared
 * machine; an in-page fetch then says "TypeError: Failed to fetch". Every smoke
 * test takes `test` from here. A route of a test's own ends in
 * `route.fallback()`, not `route.continue()`, so that its request comes here.
 */
export const test = base.extend({
  context: async ({ context }, use) => {
    // The browser's headers, its Origin among them, and the context's cookies
    await context.route("**/*", async (route) => route.fulfill({ response: await route.fetch() }));
    await use(context);
    // A request still under way when the test ends is not its failure
    for (const page of context.pages()) await page.unrouteAll({ behavior: "ignoreErrors" });
    await context.unrouteAll({ behavior: "ignoreErrors" });
  },
});

/** Logs in as the admin of `skali seed`, from the panel. */
export async function logIn(page: Page) {
  await page.goto("/");
  await page.getByRole("banner").getByRole("link", { name: "Log in" }).click();
  await page.getByLabel("Email").fill("admin@example.org");
  await page.getByLabel("Password").fill("admin-seed-password");
  // A login is a password hash and several writes, which can take longer than
  // an expect waits on a busy machine, so its answer is waited for
  const answered = page.waitForResponse("**/api/auth/login");
  await page.getByRole("button", { name: "Log in" }).click();
  expect((await answered).status()).toBe(200);
}

/** Logged in, once the panel says so. */
export async function asAdmin(page: Page) {
  await logIn(page);
  await expect(page.getByRole("banner").locator("button[aria-expanded]")).toBeVisible();
}
