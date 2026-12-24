import { expect, test } from "@playwright/test";

// The one browser test: the whole stack, from the panel, through the login page and back,
// and on to an admin page.
// The account is the admin of `skali seed`.
test.use({ viewport: { width: 1440, height: 900 } });

test("the seeded admin logs in, sees the Hello tile and opens Users", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("banner").getByRole("link", { name: "Log in" }).click();
  await page.getByLabel("Email").fill("admin@example.org");
  await page.getByLabel("Password").fill("admin-seed-password");
  await page.getByRole("button", { name: "Log in" }).click();

  // The Hello tile is public: only a logged-in panel says the login worked
  const button = page.getByRole("banner").locator("button[aria-expanded]");
  const logOut = page.getByRole("banner").getByRole("button", { name: "Log out" });
  await button.click();
  await expect(logOut).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(logOut).toBeHidden();
  await expect(button).toBeFocused();
  // Not "Hello settings", which the admin sees too
  await expect(page.getByRole("link", { name: /^Hello(?! settings)/ })).toHaveAttribute(
    "href",
    "/hello",
  );

  await button.click();
  await page.getByRole("banner").getByRole("link", { name: "Users" }).click();
  await expect(logOut).toBeHidden();
  // The list, not the page: the email has to come from the server
  await expect(page.getByRole("list", { name: "Users" })).toContainText("admin@example.org");

  // On a narrow screen the button is the initials alone, and going elsewhere
  // closes the menu
  await page.setViewportSize({ width: 375, height: 700 });
  expect((await button.boundingBox())!.width).toBeLessThan(48);
  await button.click();
  await expect(logOut).toBeInViewport({ ratio: 1 });
  await page.goBack();
  await expect(logOut).toBeHidden();
});
