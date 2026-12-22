import { expect, test } from "@playwright/test";

// The one browser test: the whole stack, from the login page to the panel.
// The account is the admin of `skali seed`.
test("the seeded admin logs in and sees the Hello tile as available", async ({ page }) => {
  await page.goto("/login");
  await page.getByLabel("Email").fill("admin@example.org");
  await page.getByLabel("Password").fill("admin-seed-password");
  await page.getByRole("button", { name: "Log in" }).click();

  // The Hello tile is public: only a logged-in panel says the login worked
  await expect(page.getByRole("button", { name: "Log out" })).toBeVisible();
  await expect(page.getByRole("link", { name: /^Hello\s*Available$/ })).toBeVisible();
});
