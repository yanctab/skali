import { expect, test } from "@playwright/test";

// The one browser test: the whole stack, from the panel, through the login page and back.
// The account is the admin of `skali seed`.
test("the seeded admin logs in and sees the Hello tile as available", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("banner").getByRole("link", { name: "Log in" }).click();
  await page.getByLabel("Email").fill("admin@example.org");
  await page.getByLabel("Password").fill("admin-seed-password");
  await page.getByRole("button", { name: "Log in" }).click();

  // The Hello tile is public: only a logged-in panel says the login worked
  await expect(page.getByRole("button", { name: "Log out" })).toBeVisible();
  await expect(page.getByRole("link", { name: /^Hello\s*Available$/ })).toBeVisible();
});
