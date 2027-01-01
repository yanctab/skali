import { expect, logIn, test, type Locator, type Page } from "./fixtures";

// Where the keyboard focus is while a change is saved and after it: only a
// browser takes the focus off a control that is disabled or removed.
test.use({ viewport: { width: 1440, height: 900 } });

/** Logged in, once the panel says so. */
async function asAdmin(page: Page) {
  await logIn(page);
  await expect(page.getByRole("banner").locator("button[aria-expanded]")).toBeVisible();
}

/**
 * Holds back each write with `method` to `url` until `answer` is called. It then
 * goes to the server, or is answered with `made`, where the server has no such
 * thing to do.
 */
async function hold(page: Page, url: string, method: string, made?: object) {
  let writes = 0;
  let answer = () => {};
  await page.route(url, async (route) => {
    if (route.request().method() !== method) {
      return route.fallback();
    }
    writes++;
    await new Promise<void>((resolve) => (answer = resolve));
    await (made ? route.fulfill({ json: made }) : route.fallback());
  });
  return { writes: () => writes, answer: () => answer() };
}

/** Whether a button says to a screen reader that it is busy. */
async function busy(button: Locator, is = true) {
  await expect(button).toHaveAttribute("aria-busy", String(is));
}

/** A write of the panel's own, to set a test up. */
async function send<T>(page: Page, path: string, body?: object, method = "POST"): Promise<T> {
  return page.evaluate(
    async ([path, body, method]) => {
      const response = await fetch(path as string, {
        method: method as string,
        headers: body ? { "Content-Type": "application/json" } : {},
        body: body ? JSON.stringify(body) : undefined,
      });
      if (!response.ok) throw new Error(`${path}: ${response.status}`);
      return response.headers.get("Content-Type")?.includes("json") ? response.json() : undefined;
    },
    [path, body, method] as const,
  );
}

async function invite(page: Page, email: string, name: string) {
  const answer = await send<{ user: { id: number } }>(page, "/api/admin/users", { email, name });
  return answer.user.id;
}

/** Waits: the focus stays, and the button is dimmed and says it cannot be used. */
async function waitsWithFocus(page: Page, name: string) {
  const button = page.locator(":focus");
  await expect(button).toHaveAccessibleName(name);
  await expect(button).toHaveAttribute("aria-disabled", "true");
  await expect(button).not.toHaveAttribute("disabled");
  await expect(button).toHaveCSS("opacity", "0.6");
}

test("a user's buttons keep the focus while they save, and Delete leaves it in the list", async ({
  page,
}) => {
  await asAdmin(page);
  await invite(page, "focus-one@example.org", "Focus One");
  await invite(page, "focus-two@example.org", "Focus Two");
  await page.goto("/admin/users");
  await page.getByLabel("Search by email or name").fill("focus-");
  const rows = page.getByRole("list", { name: "Users" }).locator(":scope > li");
  const one = rows.filter({ hasText: "Focus One" });

  const link = await hold(page, "**/password-link", "POST");
  const passwordLink = one.getByRole("button", { name: "Password link" });
  await passwordLink.press("Enter");
  await expect.poll(link.writes).toBe(1);
  await waitsWithFocus(page, "Password link");
  await page.keyboard.press("Enter");
  await page.keyboard.press("Space");
  link.answer();
  await expect(passwordLink).toHaveAttribute("aria-disabled", "false");
  await expect(passwordLink).toBeFocused();
  expect(link.writes()).toBe(1);

  // Asked first: the focus comes back from the question
  const disable = await hold(page, "**/disable", "POST");
  await one.getByRole("button", { name: "Disable" }).press("Enter");
  await page.getByRole("dialog").getByRole("button", { name: "Disable" }).press("Enter");
  await expect.poll(disable.writes).toBe(1);
  await waitsWithFocus(page, "Disable");
  disable.answer();
  await expect(one.getByRole("button", { name: "Re-enable" })).toBeFocused();

  // The row goes: the next one has the focus, not the top of the page
  await one.getByRole("button", { name: "Delete" }).press("Enter");
  await page.getByRole("dialog").getByRole("button", { name: "Delete" }).press("Enter");
  await expect(one).toHaveCount(0);
  await expect(rows.filter({ hasText: "Focus Two" })).toBeFocused();
});

test("a group's buttons keep the focus, and it stays near what is removed", async ({ page }) => {
  await asAdmin(page);
  await send(page, "/api/admin/groups", { name: "focus-crew", title: "Focus crew" });
  for (const [email, name] of [
    ["crew-ann@example.org", "Crew Ann"],
    ["crew-bo@example.org", "Crew Bo"],
  ]) {
    const id = await invite(page, email, name);
    await send(page, `/api/admin/groups/focus-crew/members/${id}`, undefined, "PUT");
  }
  await page.goto("/admin/groups");
  const groups = page.getByRole("list", { name: "Groups" }).locator(":scope > li");
  const crew = groups.filter({ hasText: "Focus crew" });
  const members = crew.locator("summary", { hasText: "Members" });
  await members.click();

  const remove = await hold(page, "**/members/*", "DELETE");
  await crew.getByRole("button", { name: "Remove crew-ann@example.org" }).press("Enter");
  await expect.poll(remove.writes).toBe(1);
  await waitsWithFocus(page, "Remove crew-ann@example.org");
  await page.keyboard.press("Enter");
  remove.answer();
  const left = crew.getByRole("list", { name: "Members of focus-crew" }).getByRole("listitem");
  await expect(left).toHaveCount(1);
  await expect(left).toBeFocused();
  expect(remove.writes()).toBe(1);

  await crew.getByRole("button", { name: "Remove crew-bo@example.org" }).press("Enter");
  await expect.poll(remove.writes).toBe(2);
  remove.answer();
  await expect(members).toBeFocused();

  // A new name is a new row: its Rename has the focus
  await crew.getByRole("button", { name: "Rename" }).press("Enter");
  await crew.getByLabel("New name").fill("focus-team");
  await crew.getByRole("button", { name: "Save" }).press("Enter");
  await expect(crew.getByText("focus-team")).toBeVisible();
  await expect(crew.getByRole("button", { name: "Rename" })).toBeFocused();

  await crew.getByRole("button", { name: "Delete" }).press("Enter");
  await page.getByRole("dialog").getByRole("button", { name: "Delete group" }).press("Enter");
  await expect(crew).toHaveCount(0);
  await expect(page.locator("li:focus")).toHaveCount(1);
});

test("a file field keeps the focus and opens nothing while it uploads", async ({ page }) => {
  await asAdmin(page);
  await page.goto("/admin/theme");
  const field = page.getByLabel("Upload a logo");
  let choosers = 0;
  page.on("filechooser", () => choosers++);
  const upload = await hold(page, "**/api/admin/theme/logo", "PUT");

  await field.focus();
  await field.setInputFiles({
    name: "pixel.png",
    mimeType: "image/png",
    buffer: Buffer.from(
      "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8/5+hHgAHggJ/PchI7wAAAABJRU5ErkJggg==",
      "base64",
    ),
  });
  await expect.poll(upload.writes).toBe(1);
  await expect(field).toBeFocused();
  await expect(field).toHaveAttribute("aria-disabled", "true");
  await expect(field).not.toHaveAttribute("disabled");
  await page.keyboard.press("Enter");
  await page.keyboard.press("Space");
  await field.click({ force: true });
  upload.answer();
  await expect(field).toHaveAttribute("aria-disabled", "false");
  await expect(field).toBeFocused();
  expect(choosers).toBe(0);
  await page.keyboard.press("Enter");
  await expect.poll(() => choosers).toBe(1);

  // The button goes with the logo: its field has the focus
  const removal = await hold(page, "**/api/admin/theme/logo", "DELETE");
  const remove = page.getByRole("button", { name: "Remove logo" });
  await remove.press("Enter");
  await expect.poll(removal.writes).toBe(1);
  await waitsWithFocus(page, "Remove logo");
  removal.answer();
  await expect(remove).toHaveCount(0);
  await expect(field).toBeFocused();
});

// Reset only fills in the form, so it has no write to wait for. The colours are the
// whole server's, and panel.spec.ts saves and reads them while this runs: Save and
// Undo are answered here and never reach the server
test("Save, Reset and Undo on the Theme page keep the focus", async ({ page }) => {
  await asAdmin(page);
  // So there is an Undo button, also where nothing was saved yet
  await page.route("**/api/admin/theme/undo", (route) =>
    route.fulfill({ json: { available: true } }),
  );
  await page.goto("/admin/theme");
  const save = page.getByRole("button", { name: "Save", exact: true });
  const reset = page.getByRole("button", { name: "Reset to defaults" });
  const undo = page.getByRole("button", { name: "Undo last save" });
  const status = page.getByRole("status").filter({ hasText: /\S/ });
  // A change, so that there is something to save and to undo
  await page.getByLabel("Dark surface (hero)").fill("#17402f");

  const saving = await hold(page, "**/api/admin/theme", "PATCH", {});
  await save.press("Enter");
  await expect.poll(saving.writes).toBe(1);
  await waitsWithFocus(page, "Save");
  saving.answer();
  await expect(status).toHaveText("Saved.");
  await expect(save).toBeFocused();
  await page.keyboard.press("Tab");
  await expect(reset).toBeFocused();

  await reset.press("Enter");
  await expect(reset).toBeFocused();
  await page.keyboard.press("Tab");
  await expect(undo).toBeFocused();

  const undoing = await hold(page, "**/api/admin/theme/undo", "POST", {});
  await undo.press("Enter");
  await expect.poll(undoing.writes).toBe(1);
  await waitsWithFocus(page, "Undo last save");
  undoing.answer();
  await expect(status).toHaveText("The previous colours are back.");
  await expect(undo).toBeFocused();
  // The sample below comes next
  await page.keyboard.press("Tab");
  await expect(page.getByRole("group", { name: "Sample" }).locator(":focus")).toHaveCount(1);
});

// A tile's page: its form is sent neither by Enter in the field nor by its
// button while it saves
test("the Hello settings send once, and their button keeps the focus", async ({ page }) => {
  await asAdmin(page);
  await page.getByRole("link", { name: /^Hello settings/ }).click();
  const field = page.getByLabel("Greeting");
  const button = page.getByRole("button", { name: "Change greeting" });
  const save = await hold(page, "**/api/modules/hello/greeting", "PUT");

  await field.press("Enter");
  await expect.poll(save.writes).toBe(1);
  await expect(button).toHaveAttribute("aria-disabled", "true");
  await field.press("Enter");
  save.answer();
  await expect(button).toHaveAttribute("aria-disabled", "false");
  expect(save.writes()).toBe(1);

  await button.press("Space");
  await expect.poll(save.writes).toBe(2);
  await waitsWithFocus(page, "Change greeting");
  await page.keyboard.press("Space");
  await page.keyboard.press("Enter");
  await button.click({ force: true });
  save.answer();
  await expect(button).toHaveAttribute("aria-disabled", "false");
  await expect(button).toBeFocused();
  expect(save.writes()).toBe(2);
});

test("a user's groups and tiles keep the focus near what is removed", async ({ page }) => {
  await asAdmin(page);
  const id = await invite(page, "near@example.org", "Near User");
  await send(page, `/api/admin/groups/office/members/${id}`, undefined, "PUT");
  await send(page, "/api/admin/tiles/hello/grants", { kind: "user", user: id });
  await page.goto("/admin/users");
  await page.getByLabel("Search by email or name").fill("near@");
  const user = page.getByRole("list", { name: "Users" }).locator(":scope > li");

  const groups = user.locator("summary", { hasText: "Manage groups" });
  await groups.click();
  await user.getByRole("button", { name: "Remove near@example.org from office" }).press("Enter");
  await expect(groups).toBeFocused();

  // The public has the tile too, so its row stays without the button
  await user.locator("summary", { hasText: "Manage tiles" }).click();
  const remove = user.getByRole("button", { name: /^Remove the direct grant of Hello/ });
  await remove.press("Enter");
  await expect(remove).toHaveCount(0);
  await expect(user.locator("li:focus")).toContainText("Hello");
});

test("the focus goes to what takes the place of the Set password form", async ({ page }) => {
  await asAdmin(page);
  const { link } = await send<{ link: string }>(page, "/api/admin/users", {
    email: "setter@example.org",
    name: "Setter",
  });
  await page.goto(link);
  await page.getByLabel("New password").fill("a-long-enough-password");
  await page.getByRole("button", { name: "Set password" }).press("Enter");
  await expect(page.locator("div:focus")).toContainText("Log in");
});

test("an event's Delete in the list waits with the focus, which then stays in the list", async ({
  page,
}) => {
  await asAdmin(page);
  for (const [title, day] of [
    ["Focus first", "2097-03-01"],
    ["Focus second", "2097-03-02"],
  ]) {
    await send(page, "/api/modules/calendar/events", {
      ...{ kind: "event", title, team: "", venue: "", description: "" },
      ...{ starts_at: `${day}T18:00`, ends_at: `${day}T19:00` },
      ...{ home: null, away: null, series: null, gathers_at: null },
    });
  }
  await page.goto("/calendar");
  await page.getByRole("tab", { name: "List" }).click();
  const button = page.getByRole("button", { name: "Delete Focus first" });

  const remove = await hold(page, "**/api/modules/calendar/events/*", "DELETE");
  await button.press("Enter");
  await page.getByRole("dialog").getByRole("button", { name: "Delete event" }).press("Enter");
  await expect.poll(remove.writes).toBe(1);
  await waitsWithFocus(page, "Delete Focus first");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("dialog")).toHaveCount(0);
  remove.answer();
  await expect(button).toHaveCount(0);
  // The next event is on another day: its row has the focus all the same
  await expect(page.locator("li:focus")).toContainText("Focus second");
  expect(remove.writes()).toBe(1);
});

test("a calendar source's Delete waits with the focus, which then goes to the next source", async ({
  page,
}) => {
  await asAdmin(page);
  for (const name of ["Focus source A", "Focus source B"]) {
    await send(page, "/api/modules/calendar/admin/sources", {
      ...{ name, sync_daily: false, kind: "svenskalag", url: "https://example.org/feed" },
      ...{ team_suffix: "", cup_words: [], practice_words: [] },
    });
  }
  await page.goto("/calendar/admin");
  const button = page.getByRole("button", { name: "Delete Focus source A" });

  const remove = await hold(page, "**/api/modules/calendar/admin/sources/*", "DELETE");
  await button.press("Enter");
  await page.getByRole("dialog").getByRole("button", { name: "Delete source" }).press("Enter");
  await expect.poll(remove.writes).toBe(1);
  await waitsWithFocus(page, "Delete Focus source A");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("dialog")).toHaveCount(0);
  remove.answer();
  await expect(button).toHaveCount(0);
  await expect(page.locator("li:focus")).toContainText("Focus source B");
  expect(remove.writes()).toBe(1);
});

/** The calendar's list with two events of this test's own, a day apart. */
async function twoEvents(page: Page, name: string, year: number) {
  for (const [title, day] of [
    [`${name} first`, `${year}-03-01`],
    [`${name} second`, `${year}-03-02`],
  ]) {
    await send(page, "/api/modules/calendar/events", {
      ...{ kind: "event", title, team: "", venue: "", description: "" },
      ...{ starts_at: `${day}T18:00`, ends_at: `${day}T19:00` },
      ...{ home: null, away: null, series: null, gathers_at: null },
    });
  }
  await page.goto("/calendar");
  await page.getByRole("tab", { name: "List" }).click();
}

/**
 * Answers the question about a delete asked for from the details or the form, and
 * looks at the focus: on the Delete called `waiting` while it saves, then on the
 * next row. Soft, so that a run tells both.
 */
async function deletesWithFocus(page: Page, name: string, waiting: string) {
  const remove = await hold(page, "**/api/modules/calendar/events/*", "DELETE");
  await page.keyboard.press("Enter");
  await page.getByRole("dialog").getByRole("button", { name: "Delete event" }).press("Enter");
  await expect.poll(remove.writes).toBe(1);
  await expect(page.getByRole("dialog")).toHaveCount(0);
  const focused = page.locator(":focus");
  await expect.soft(focused).toHaveAccessibleName(waiting, { timeout: 1000 });
  await expect.soft(focused).toHaveAttribute("aria-disabled", "true", { timeout: 1000 });
  await page.keyboard.press("Enter");
  await expect.soft(page.getByRole("dialog")).toHaveCount(0, { timeout: 1000 });
  remove.answer();
  await expect(page.getByRole("button", { name: `Delete ${name} first` })).toHaveCount(0);
  await expect.soft(page.locator("li:focus")).toContainText(`${name} second`);
}

test("a delete from an event's details keeps the focus at its row", async ({ page }) => {
  await asAdmin(page);
  await twoEvents(page, "Pane", 2096);
  await page.getByRole("button", { name: "Pane first", exact: true }).press("Enter");
  const details = page.getByRole("region", { name: "Pane first" });
  await details.getByRole("button", { name: "Delete" }).focus();
  // The details close with the question: the focus waits at the event's row
  await deletesWithFocus(page, "Pane", "Delete Pane first");
});

test("a delete from an event's edit form keeps the focus at its row", async ({ page }) => {
  await asAdmin(page);
  await twoEvents(page, "Form", 2095);
  await page.getByRole("button", { name: "Edit Form first" }).press("Enter");
  await page.locator("form").getByRole("button", { name: "Delete", exact: true }).focus();
  // The form stays until the event is gone, so its Delete is the one that waits
  await deletesWithFocus(page, "Form", "Delete");
});

// Only a sync tags an event "may be a game", so the list and the answer are made
test('the buttons that answer "may be a game" wait with the focus', async ({ page }) => {
  await asAdmin(page);
  const added = await send<{ id: number }>(page, "/api/modules/calendar/events", {
    ...{ kind: "event", title: "Maybe side - Other side", team: "", venue: "", description: "" },
    ...{ starts_at: "2094-03-01T18:00", ends_at: "2094-03-01T19:00" },
    ...{ home: null, away: null, series: null, gathers_at: null },
  });
  type Listed = { id: number; maybe_game: boolean; home: string | null; away: string | null };
  const sides = { home: "Maybe side", away: "Other side" };
  let tagged: Listed | undefined;
  await page.route("**/api/modules/calendar/events?*", async (route) => {
    const response = await route.fetch();
    const body = (await response.json()) as { events: Listed[] };
    for (const event of body.events) {
      if (event.id !== added.id) continue;
      tagged = Object.assign(event, sides, { maybe_game: true });
    }
    await route.fulfill({ response, json: body });
  });
  await page.goto("/calendar");
  await page.getByRole("tab", { name: "List" }).click();
  await page.getByRole("button", { name: "Maybe side - Other side", exact: true }).press("Enter");
  const details = page.getByRole("region", { name: "Maybe side - Other side" });
  const yes = details.getByRole("button", { name: "Mark as game" });
  const no = details.getByRole("button", { name: "Not a game" });

  const answered = { ...tagged!, maybe_game: false, marked: true, kind: "match" };
  const mark = await hold(page, "**/api/modules/calendar/events/*/game", "PUT", answered);
  await yes.press("Enter");
  await expect.poll(mark.writes).toBe(1);
  await waitsWithFocus(page, "Mark as game");
  await busy(yes);
  await busy(no, false);
  await page.keyboard.press("Enter");
  await page.keyboard.press("Space");
  await no.press("Enter");
  await waitsWithFocus(page, "Not a game");
  mark.answer();
  // Both go with the tag: what the event now is has the focus
  await expect(yes).toHaveCount(0);
  await expect(details.locator("div:focus")).toContainText("Match");
  expect(mark.writes()).toBe(1);
});

test("the Save of the requests for new times keeps the focus and saves once", async ({ page }) => {
  await asAdmin(page);
  await page.goto("/calendar/admin");
  await page.getByRole("tab", { name: "Game changes" }).click();
  const button = page.getByRole("button", { name: "Save", exact: true });

  const save = await hold(page, "**/api/modules/calendar/admin/game-changes", "PUT");
  await button.press("Enter");
  await expect.poll(save.writes).toBe(1);
  await waitsWithFocus(page, "Save");
  await busy(button);
  await page.keyboard.press("Enter");
  await page.keyboard.press("Space");
  await page.getByRole("spinbutton").press("Enter");
  save.answer();
  await expect(button).toHaveAttribute("aria-disabled", "false");
  await expect(button).toHaveCSS("opacity", "1");
  await busy(button, false);
  expect(save.writes()).toBe(1);
});

/** A match of this test's own, far ahead, opened in the game schedule. */
async function openGame(page: Page, team: string, day: string) {
  const { title } = await addGame(page, team, day);
  await page.goto("/calendar/games");
  await page.getByRole("tab", { name: "List" }).click();
  await page.getByRole("button", { name: `${team} – Visitors`, exact: true }).press("Enter");
  return page.getByRole("region", { name: title });
}

/** Adds that match. */
async function addGame(page: Page, team: string, day: string) {
  return send<{ id: number; title: string }>(page, "/api/modules/calendar/events", {
    ...{ kind: "match", title: `${team} - Visitors`, team, venue: "", description: "" },
    ...{ starts_at: `${day}T18:00`, ends_at: `${day}T19:00` },
    ...{ home: team, away: "Visitors", series: null, gathers_at: null },
  });
}

test("Save draft and Remove draft wait with the focus", async ({ page }) => {
  await asAdmin(page);
  const details = await openGame(page, "Draft side", "2094-04-01");
  await details.getByRole("button", { name: "Ask for a new time" }).press("Enter");
  await details.getByLabel("Date").fill("2094-05-01");
  const save = details.getByRole("button", { name: "Save draft" });
  const drafts = "**/api/modules/calendar/games/requests/drafts/*";

  const first = await hold(page, drafts, "PUT");
  await save.press("Enter");
  await expect.poll(first.writes).toBe(1);
  await waitsWithFocus(page, "Save draft");
  await busy(save);
  await page.keyboard.press("Enter");
  await page.keyboard.press("Space");
  await details.getByLabel("Date").press("Enter");
  first.answer();
  // The form goes with its button: the button that opens it has the focus
  const change = details.getByRole("button", { name: "Change the draft" });
  await expect(change).toBeFocused();
  expect(first.writes()).toBe(1);

  // While one of the two saves, the other takes no press either
  await change.press("Enter");
  const remove = details.getByRole("button", { name: "Remove draft" });
  await save.press("Enter");
  await expect.poll(first.writes).toBe(2);
  await remove.press("Enter");
  await waitsWithFocus(page, "Remove draft");
  await busy(save);
  await busy(remove, false);
  await expect(page.getByRole("dialog")).toHaveCount(0);
  first.answer();
  await expect(change).toBeFocused();

  await change.press("Enter");
  const removal = await hold(page, "**/api/modules/calendar/games/requests/*", "DELETE");
  await remove.press("Enter");
  await page.getByRole("dialog").getByRole("button", { name: "Remove draft" }).press("Enter");
  await expect.poll(removal.writes).toBe(1);
  await waitsWithFocus(page, "Remove draft");
  await busy(remove);
  await busy(save, false);
  await page.keyboard.press("Enter");
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await save.press("Enter");
  await waitsWithFocus(page, "Save draft");
  removal.answer();
  await expect(details.getByRole("button", { name: "Ask for a new time" })).toBeFocused();
  expect(removal.writes()).toBe(1);
});

/** How many times a screen reader finds `line` on the page. */
async function timesSaid(page: Page, line: string) {
  return (await page.getByRole("main").ariaSnapshot()).split(line).length - 1;
}

/** Presses Send request on a draft of `team`'s, and holds the answer back. */
async function sendingRequest(page: Page, team: string, day: string) {
  await asAdmin(page);
  const game = await addGame(page, team, day);
  type Draft = { id: number };
  await send(
    page,
    `/api/modules/calendar/games/requests/drafts/${game.id}`,
    { suggestions: [{ date: "2094-07-01" }], comment: "" },
    "PUT",
  );
  const { drafts } = await send<{ drafts: Draft[] }>(
    page,
    "/api/modules/calendar/games/requests",
    undefined,
    "GET",
  );
  await page.goto("/calendar/games");
  const button = page.getByRole("button", { name: "Send request" });

  const sent = { requests: 1, to: "Someone" };
  const sending = await hold(page, "**/api/modules/calendar/games/requests/send", "POST", sent);
  // The drafts can show before the saved filter is read, and until then the page
  // is inert: a key pressed then goes nowhere
  await expect(async () => {
    await button.focus();
    await expect(button).toBeFocused({ timeout: 100 });
  }).toPass();
  await button.press("Enter");
  await expect.poll(sending.writes).toBe(1);
  await waitsWithFocus(page, "Send request");
  await busy(button);
  await page.keyboard.press("Enter");
  await page.keyboard.press("Space");
  /** Answers that it was sent. */
  async function answer() {
    // The server still has the drafts, which a real send would have taken
    for (const { id } of drafts) {
      await send(page, `/api/modules/calendar/games/requests/${id}`, undefined, "DELETE");
    }
    sending.answer();
  }
  return { button, writes: sending.writes, answer };
}

// The server has nobody to mail here, so the answer that it was sent is made
test("Send request waits with the focus, which then goes to what was sent", async ({ page }) => {
  const { button, writes, answer } = await sendingRequest(page, "Send side", "2094-06-01");
  await answer();
  await expect(button).toHaveCount(0);
  await expect(page.locator("div:focus")).toHaveAccessibleName(/Sent to Someone/);
  expect(await timesSaid(page, "Sent to Someone")).toBe(1);
  expect(writes()).toBe(1);
});

test("what was sent is said once also to one who has moved on", async ({ page }) => {
  const { button, answer } = await sendingRequest(page, "Moved side", "2094-08-01");
  const tab = page.getByRole("tab", { name: "List" });
  await tab.focus();
  await answer();
  await expect(button).toHaveCount(0);
  await expect(page.getByRole("status").filter({ hasText: "Sent to Someone" })).toHaveCount(1);
  await expect(tab).toBeFocused();
  expect(await timesSaid(page, "Sent to Someone")).toBe(1);
});
