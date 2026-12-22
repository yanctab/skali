import { expect, test } from "@playwright/test";

// The one browser test: the whole stack, from the panel, through the login page and back,
// and on to an admin page.
// The account is the admin of `skali seed`.
test("the seeded admin logs in, sees the Hello tile and opens Users", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("banner").getByRole("link", { name: "Log in" }).click();
  await page.getByLabel("Email").fill("admin@example.org");
  await page.getByLabel("Password").fill("admin-seed-password");
  await page.getByRole("button", { name: "Log in" }).click();

  // The Hello tile is public: only a logged-in panel says the login worked
  await expect(page.getByRole("button", { name: "Log out" })).toBeVisible();
  // Not "Hello settings", which the admin sees too
  await expect(page.getByRole("link", { name: /^Hello(?! settings)/ })).toHaveAttribute(
    "href",
    "/hello",
  );

  await page
    .getByRole("navigation", { name: "Main menu" })
    .getByRole("link", { name: "Users" })
    .click();
  // The list, not the page: the email has to come from the server
  await expect(page.getByRole("list", { name: "Users" })).toContainText("admin@example.org");
});
