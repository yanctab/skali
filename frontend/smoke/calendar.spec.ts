import { expect, logIn, test, type Page } from "./fixtures";

// The calendar, in what only a browser does: the keys of a list, and what a
// window's width makes of a page.
test.use({ viewport: { width: 1440, height: 900 } });

/** Logged in, once the panel says so. */
async function asAdmin(page: Page) {
  await logIn(page);
  await expect(page.getByRole("banner").locator("button[aria-expanded]")).toBeVisible();
}

/** A write of the panel's own, to set a test up. */
async function send(page: Page, path: string, body: object, method = "POST") {
  await page.evaluate(
    async ([path, body, method]) => {
      const response = await fetch(path as string, {
        method: method as string,
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(body),
      });
      if (!response.ok) throw new Error(`${path}: ${response.status}`);
    },
    [path, body, method] as const,
  );
}

/** An event added by hand, on `day` at 18:00. */
async function addEvent(page: Page, day: string, fields: object) {
  await send(page, "/api/modules/calendar/events", {
    ...{ kind: "event", team: "", venue: "", description: "" },
    ...{ starts_at: `${day}T18:00`, ends_at: `${day}T19:30` },
    ...{ home: null, away: null, series: null, gathers_at: null },
    ...fields,
  });
}

test("a team's colour list saves only a real choice, and has one width", async ({ page }) => {
  await asAdmin(page);
  await addEvent(page, "2094-03-01", { title: "Colour practice", team: "Smoke Colours" });
  // A run before this one on the same database has moved the colour down the
  // list, where the arrows would end up at its last entry
  const start = { team: "Smoke Colours", colour: 1 };
  await send(page, "/api/modules/calendar/admin/teams/colour", start, "PUT");
  await page.goto("/calendar/admin");
  await page.getByRole("tab", { name: "Teams" }).click();
  const list = page.getByLabel("Colour for Smoke Colours");
  const stored = await list.inputValue();
  let writes = 0;
  page.on("request", (request) => {
    if (request.url().endsWith("/admin/teams/colour")) writes++;
  });

  // Passing colours with the arrows is no choice, and Escape takes the move back
  await list.focus();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowDown");
  await expect(list).not.toHaveValue(stored);
  await page.keyboard.press("Escape");
  await expect(list).toHaveValue(stored);
  expect(writes).toBe(0);

  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowDown");
  // Says apart a list that did not take the keys from a save that is slow
  await expect(list).not.toHaveValue(stored);
  const moved = await list.inputValue();
  // The save may take longer than an expect waits, where the machine stalls, so
  // its answer is waited for; what the page says of it comes after
  const answered = page.waitForResponse("**/admin/teams/colour");
  await page.keyboard.press("Enter");
  expect((await answered).status()).toBe(204);
  await expect(page.getByRole("status")).toContainText("Smoke Colours");
  await expect(list).toHaveValue(moved);
  expect(writes).toBe(1);

  await page.keyboard.press("ArrowUp");
  await page.keyboard.press("Tab");
  await expect.poll(() => writes).toBe(2);

  // One width, at 1440 and at 375 px
  const widths = () =>
    page
      .getByLabel(/^Colour for /)
      .evaluateAll((lists) => [
        ...new Set(lists.map((list) => list.getBoundingClientRect().width)),
      ]);
  expect(await widths()).toHaveLength(1);
  await page.setViewportSize({ width: 375, height: 800 });
  expect(await widths()).toHaveLength(1);
});

for (const [width, shown] of [
  [1440, "beside the calendar"],
  [768, "as a sheet"],
] as const) {
  test(`what is typed in an event's form ${shown} is not lost unasked`, async ({ page }) => {
    await page.setViewportSize({ width, height: 900 });
    await asAdmin(page);
    const title = `Unsaved at ${width}`;
    await addEvent(page, "2093-03-01", { title });
    await page.goto("/calendar");
    await page.getByRole("tab", { name: "List" }).click();
    await page.getByRole("button", { name: title, exact: true }).click();
    const form = page.locator("form");
    const details = page.getByRole(width === 768 ? "dialog" : "region", { name: "Edit event" });
    await page.getByRole("button", { name: "Edit", exact: true }).click();
    const venue = form.getByLabel("Venue");
    await venue.fill("North Hall");

    const question = page.getByRole("dialog").filter({ hasText: "are not saved" });
    /** The question is there, and answered with Cancel leaves all as typed. */
    async function asked() {
      await expect(question).toBeVisible();
      await question.getByRole("button", { name: "Cancel" }).click();
      await expect(question).toHaveCount(0);
      await expect(venue).toHaveValue("North Hall");
    }

    await details.getByRole("button", { name: "Close" }).click();
    await asked();
    // Over the sheet, or beside the pane: the top left of the page
    await page.mouse.click(5, 5);
    await asked();
    if (width === 1440) {
      // What the tap was on is not done either
      await page.getByRole("button", { name: "Add event" }).click();
      await asked();
      await expect(form).toHaveCount(1);
    }

    await details.getByRole("button", { name: "Close" }).click();
    await question.getByRole("button", { name: "Discard changes" }).click();
    await expect(form).toHaveCount(0);

    // With nothing typed it closes at once
    await page.getByRole("button", { name: title, exact: true }).click();
    await page.getByRole("button", { name: "Edit", exact: true }).click();
    await details.getByRole("button", { name: "Close" }).click();
    await expect(form).toHaveCount(0);
    await expect(question).toHaveCount(0);
  });
}

/** The panel in `language`, for this page alone: the other tests keep theirs. */
async function inLanguage(page: Page, language: string) {
  await page.route("**/api/theme", async (route) => {
    const response = await route.fetch();
    await route.fulfill({ response, json: { ...(await response.json()), language } });
  });
}

// Far from every other test's events, so that the week holds these alone
const wednesday = "2092-03-05";

test("a week and a day at 768 px show each game whole, in Swedish and English", async ({
  page,
}) => {
  await page.clock.setFixedTime(`${wednesday}T12:00:00`);
  await page.setViewportSize({ width: 768, height: 1000 });
  await asAdmin(page);
  const game = (day: string, team: string, home: string, away: string) =>
    addEvent(page, day, { kind: "match", title: "", team, home, away, venue: "Sporthallen" });
  for (const team of ["Flickor Gul", "Flickor Vit", "Flickor Blå"]) {
    await game("2092-03-03", team, "Skogsby Innebandyklubb", "Sjöängens Gymnastikförening");
  }
  await game("2092-03-04", "Herrjuniorer", "Skogsbyskolan", "Idrottsföreningen Strandvallen");
  await game(wednesday, "Damlaget", "Skogsby Innebandyklubb", "Idrottsföreningen Strandvallen");

  for (const [language, tabs, count] of [
    ["en", ["Week", "Day"], "3 games"],
    ["sv", ["Vecka", "Dag"], "3 matcher"],
  ] as const) {
    await inLanguage(page, language);
    await page.setViewportSize({ width: 768, height: 1000 });
    await page.goto("/calendar");
    await page.getByRole("tab", { name: tabs[0] }).click();
    const name = page.locator('button [lang="sv"]', { hasText: "Strandvallen" }).first();
    await expect(name).toHaveCSS("hyphens", "auto");
    await expect(page.getByRole("button", { name: new RegExp(`^${count} `) })).toBeVisible();
    await page.setViewportSize({ width: 1440, height: 1000 });
    await expect(name).toHaveCSS("hyphens", "manual");

    await page.setViewportSize({ width: 768, height: 1000 });
    await page.getByRole("tab", { name: tabs[1], exact: true }).click();
    const box = page.getByRole("button", { name: /Damlaget|Strandvallen/ }).first();
    // An opaque colour of its own, so that no hour line shows through
    await expect(box).toHaveCSS("background-color", /^(rgb\([\d, ]+\)|color\(srgb [\d. ]+\))$/);
  }
});
