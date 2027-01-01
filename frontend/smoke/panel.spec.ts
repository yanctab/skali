import { asAdmin, expect, logIn, test, type Page } from "./fixtures";

// The browser tests, against the whole stack. The account is the admin of `skali seed`.
test.use({ viewport: { width: 1440, height: 900 } });

/** Chooses Edit panel in the menu at the top right. */
async function editPanel(page: Page) {
  const banner = page.getByRole("banner");
  await banner.locator("button[aria-expanded]").click();
  await banner.getByRole("button", { name: "Edit panel" }).click();
}

// From the panel, through the login page and back, and on to an admin page
test("the seeded admin logs in, sees the Hello tile and opens Users", async ({ page }) => {
  await logIn(page);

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

// A loaded machine can take longer over a login than an expect waits
test("the login step waits out a slow login", async ({ page }) => {
  await page.route("**/api/auth/login", async (route) => {
    await new Promise((resolve) => setTimeout(resolve, 6_000));
    await route.fallback();
  });
  await asAdmin(page);
});

// Only a browser has the history, the reload and the page that holds edit view
test("edit view is started from the menu and ended by Done or by leaving", async ({ page }) => {
  await logIn(page);
  const bar = page.getByText("Editing: click a tile to change who may use it");
  const menu = page.getByRole("banner").locator("button[aria-expanded]");
  const users = page.getByRole("list", { name: "Users" });

  await editPanel(page);
  await expect(bar).toBeVisible();
  await menu.click();
  await expect(
    page.getByRole("banner").getByRole("button", { name: "Stop editing" }),
  ).toBeVisible();
  await page.keyboard.press("Escape");
  await page.getByRole("button", { name: "Done" }).click();
  await expect(bar).toBeHidden();

  // From another page, once: not again on a reload, nor after Back and Forward
  await menu.click();
  await page.getByRole("banner").getByRole("link", { name: "Users" }).click();
  await expect(users).toBeVisible();
  await editPanel(page);
  await expect(bar).toBeVisible();
  const note = page.getByText("This is your view as an admin");
  await page.reload();
  await expect(note).toBeVisible();
  await expect(bar).toBeHidden();
  await page.goBack();
  await expect(users).toBeVisible();
  await page.goForward();
  await expect(note).toBeVisible();
  await expect(bar).toBeHidden();
});

// Only a browser lays the page out, so the edit box's size is checked here
test("the edit box fits its content", async ({ page }) => {
  await logIn(page);
  await editPanel(page);
  const tile = page.getByRole("button", { name: /^Hello(?! settings)/ });
  const box = page.getByRole("dialog");
  const everyone = box.getByRole("checkbox", { name: "The public: anyone, without logging in" });

  // A few grants. A tick shows only once the server has it, so not `check`
  await tile.click();
  for (const name of ["Board", "Office", "The public: anyone, without logging in"]) {
    const grant = box.getByRole("checkbox", { name });
    // A focus test gives Hello to the public too, and may have done so already
    if (!(await grant.isChecked())) await grant.click();
    await expect(grant).toBeChecked();
  }
  for (const email of ["member@example.org", "coach@example.org"]) {
    await box.getByLabel("Add a user").fill(email);
    await box.getByRole("button", { name: new RegExp(`^Add .*${email}`) }).click();
    await expect(box.getByRole("button", { name: `Remove ${email}` })).toBeVisible();
  }

  // Opened afresh: every option is there without scrolling inside the box
  await page.keyboard.press("Escape");
  await tile.click();
  await expect(everyone).toBeInViewport({ ratio: 1 });
  expect(await box.evaluate((element) => element.scrollHeight - element.clientHeight)).toBe(0);

  // A narrow window too low for the box: it takes what there is under the
  // menu bar, scrolls inside itself and stays inside the window
  await page.keyboard.press("Escape");
  await page.setViewportSize({ width: 375, height: 600 });
  await tile.click();
  await expect(everyone).toBeAttached();
  await expect(box).toBeInViewport({ ratio: 1 });
  const narrow = (await box.boundingBox())!;
  expect(narrow.height).toBeGreaterThan(500);
  expect(narrow.y).toBeGreaterThanOrEqual(64);
  expect(narrow.x).toBeGreaterThanOrEqual(0);
  expect(narrow.x + narrow.width).toBeLessThanOrEqual(375);
  expect(
    await box.evaluate((element) => element.scrollHeight - element.clientHeight),
  ).toBeGreaterThan(0);

  // The box of the last card, made tall by the matches of a search, ends
  // above the end of the page
  await page.keyboard.press("Escape");
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.getByRole("main").getByRole("listitem").getByRole("button").last().click();
  await box.getByLabel("Add a user").fill("example.org");
  await expect(box.getByRole("list", { name: "Matching users" })).toContainText("member@");
  const last = (await box.boundingBox())!;
  const foot = (await page.getByRole("contentinfo").boundingBox())!;
  expect(last.y + last.height).toBeLessThanOrEqual(foot.y);
});

// Only a browser lays the page out
test("the footer is at the foot of the window, or after a page that is longer", async ({
  page,
}) => {
  const footer = page.getByRole("contentinfo");
  // The document's height is in whole pixels, so the gap may be a part of one
  const foot = () =>
    footer.evaluate((element) => {
      const box = element.getBoundingClientRect();
      const inner = window.innerHeight;
      const page = document.documentElement.scrollHeight;
      return { gap: page - (box.bottom + window.scrollY), below: page - inner };
    });

  // Short pages: at the foot of the window, with nothing to scroll to
  await page.setViewportSize({ width: 1440, height: 1400 });
  for (const address of ["/login", "/no-such-page", "/"]) {
    await page.goto(address);
    await expect(footer).toHaveText("by skáli");
    if (address === "/") await expect(page.getByRole("link", { name: /^Hello/ })).toBeVisible();
    await expect(footer).toBeInViewport({ ratio: 1 });
    const { gap, below } = await foot();
    expect(gap, address).toBeCloseTo(0, 0);
    expect(below, address).toBe(0);
  }
  // On the panel it stands on the dark surface, and so has the bar's text colour
  const text = await page
    .getByRole("banner")
    .evaluate((element) => getComputedStyle(element).color);
  await expect(footer.getByText("by", { exact: true })).toHaveCSS("color", text);

  // Long ones, on a phone: after the last of the content
  await page.setViewportSize({ width: 375, height: 500 });
  await logIn(page);
  await expect(page.getByRole("banner").locator("button[aria-expanded]")).toBeVisible();
  const last = {
    "/": page.getByRole("main").getByRole("link").last(),
    "/admin/theme": page.getByLabel("Upload a background image"),
  };
  for (const [address, end] of Object.entries(last)) {
    await page.goto(address);
    await expect(end).toBeVisible();
    const { gap, below } = await foot();
    expect(gap, address).toBeCloseTo(0, 0);
    expect(below, address).toBeGreaterThan(0);
    const [content, words] = [(await end.boundingBox())!, (await footer.boundingBox())!];
    expect(content.y + content.height, address).toBeLessThanOrEqual(words.y);
  }
});

/** Logs in and opens the Theme page, with its two buttons and the hero's field. */
async function themePage(page: Page) {
  await logIn(page);
  await expect(page.getByRole("banner").locator("button[aria-expanded]")).toBeVisible();
  await page.goto("/admin/theme");
  const hero = page.getByLabel("Dark surface (hero)");
  const reset = page.getByRole("button", { name: "Reset to defaults" });
  const save = async () => {
    await page.getByRole("button", { name: "Save", exact: true }).click();
    await expect(page.getByRole("status").filter({ hasText: "Saved." })).toBeVisible();
  };
  return { hero, reset, save };
}

// Only a browser can leave the page and come back to it
test("Reset changes nothing for one who leaves the Theme page", async ({ page }) => {
  const { hero, reset, save } = await themePage(page);
  await hero.fill("#17402f");
  await save();

  await reset.click();
  await page.reload();

  await expect(hero).toHaveValue("#17402f");
});

test("Reset shows the defaults in the sample, and Save stores them", async ({ page }) => {
  const { hero, reset, save } = await themePage(page);
  const join = page
    .getByRole("group", { name: "Sample" })
    .getByRole("button", { name: "Join the club" });
  await page.getByRole("button", { name: "Plum" }).click();
  await save();

  await reset.click();
  await expect(hero).toHaveValue("#10344e");
  // The default accent, not the plum one
  await expect(join).toHaveCSS("background-color", "rgb(255, 159, 110)");
  await save();
  await page.reload();

  await expect(hero).toHaveValue("#10344e");
});

test("A saved reset stores no colour of the club's own, and Undo brings them back", async ({
  page,
}) => {
  const { hero, reset, save } = await themePage(page);
  const stored = async () => (await page.request.get("/api/theme")).json();
  await page.getByRole("button", { name: "Plum" }).click();
  await save();
  const plum = await stored();

  await reset.click();
  await save();
  expect(await stored()).toMatchObject({
    hero: null,
    accent: null,
    primary: null,
    secondary: null,
    page: null,
  });

  await page.getByRole("button", { name: "Undo last save" }).click();
  await expect(hero).toHaveValue(plum.hero);
  expect(await stored()).toEqual(plum);
});

test("Reset pressed while a save is under way is not lost", async ({ page }) => {
  const { hero, reset } = await themePage(page);
  let answer: (() => void) | undefined;
  await page.route("**/api/admin/theme", async (route) => {
    await new Promise<void>((resolve) => (answer = resolve));
    await route.fallback();
  });
  await hero.fill("#17402f");
  await page.getByRole("button", { name: "Save", exact: true }).click();
  await expect.poll(() => answer).toBeDefined();

  // The press lands now, or as soon as the button can be pressed
  const pressed = reset.click();
  await Promise.race([pressed, page.waitForTimeout(1000)]);
  answer!();
  await pressed;
  // The save is over, and has refilled the form
  await expect(page.getByRole("button", { name: "Save", exact: true })).toBeEnabled();

  await expect(hero).toHaveValue("#10344e");
});

test("Undo brings the colours from before a save back, also after a reload", async ({ page }) => {
  const { hero, save } = await themePage(page);
  await hero.fill("#17402f");
  await save();
  await hero.fill("#43204f");
  await save();

  await page.reload();
  await page.getByRole("button", { name: "Undo last save" }).click();

  await expect(hero).toHaveValue("#17402f");
  await page.reload();
  await expect(hero).toHaveValue("#17402f");
});

/**
 * The space bar on a switch of the page at `path`: saved, refused and saved
 * again, each with its write to `api` held back until it has been looked at.
 */
async function flip(page: Page, path: string, name: string, api: string) {
  const flipped = page.getByRole("switch", { name });
  let writes = 0;
  let refuse = false;
  let answer = () => {};
  await logIn(page);
  await expect(page.getByRole("banner").locator("button[aria-expanded]")).toBeVisible();
  await page.goto(path);
  // The image switch needs an image; this is one white pixel
  if (path === "/admin/theme") {
    await page.getByLabel("Upload a background image").setInputFiles({
      name: "pixel.png",
      mimeType: "image/png",
      buffer: Buffer.from(
        "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8/5+hHgAHggJ/PchI7wAAAABJRU5ErkJggg==",
        "base64",
      ),
    });
    await expect(flipped).toBeEnabled();
  }
  const before = await flipped.isChecked();
  await page.route(api, async (route) => {
    if (route.request().method() !== "PATCH") {
      return route.fallback();
    }
    writes++;
    await new Promise<void>((resolve) => (answer = resolve));
    await (refuse ? route.fulfill({ status: 500 }) : route.fallback());
  });
  const press = async () => {
    const sent = writes;
    await page.keyboard.press("Space");
    await expect.poll(() => writes).toBe(sent + 1);
  };

  // While it saves, another press sends nothing
  await flipped.focus();
  await press();
  await expect(flipped).toBeFocused();
  // Not `toBeDisabled`, which `aria-disabled` is too
  await expect(flipped).not.toHaveAttribute("disabled");
  await expect(flipped).toHaveAttribute("aria-disabled", "true");
  await page.keyboard.press("Space");
  answer();
  await expect(flipped).toHaveAttribute("aria-disabled", "false");
  await expect(flipped).toBeChecked({ checked: !before });
  await expect(flipped).toBeFocused();
  expect(writes).toBe(1);

  refuse = true;
  await press();
  answer();
  await expect(page.getByRole("main").getByRole("alert")).toBeVisible();
  await expect(flipped).toHaveAttribute("aria-disabled", "false");
  await expect(flipped).toBeChecked({ checked: !before });
  await expect(flipped).toBeFocused();

  refuse = false;
  await press();
  answer();
  await expect(flipped).toBeChecked({ checked: before });
  await expect(flipped).toBeFocused();
}

// Only a browser takes the focus off a control that gets disabled, so the
// switches that are saved as they are flipped are checked here
for (const [path, name, api] of [
  ["/admin/mcp", "Turn MCP on", "**/api/admin/mcp"],
  ["/admin/mcp", "Allow anonymous access", "**/api/admin/mcp"],
  ["/admin/theme", "Show the image behind the panel", "**/api/admin/theme"],
]) {
  test(`the switch "${name}" keeps the keyboard focus while it saves`, async ({ page }) => {
    await flip(page, path, name, api);
  });
}

// Save is clicked, so the focus is on it; while the write is held back, a
// second press sends nothing and the focus stays
test("Save on the General page keeps the keyboard focus while it saves", async ({ page }) => {
  const save = page.getByRole("button", { name: "Save", exact: true });
  let writes = 0;
  let answer = () => {};
  await logIn(page);
  await expect(page.getByRole("banner").locator("button[aria-expanded]")).toBeVisible();
  await page.goto("/admin/general");
  await page.route("**/api/admin/settings", async (route) => {
    if (route.request().method() !== "PUT") {
      return route.fallback();
    }
    writes++;
    await new Promise<void>((resolve) => (answer = resolve));
    await route.fallback();
  });

  await page.getByLabel("Timezone").fill("europe/stockholm");
  await save.click();
  await expect.poll(() => writes).toBe(1);
  await expect(save).toBeFocused();
  await expect(save).not.toHaveAttribute("disabled");
  await expect(save).toHaveAttribute("aria-disabled", "true");
  await page.keyboard.press("Enter");
  answer();
  // The mail form has a status of its own, which stays empty
  await expect(page.getByRole("status").filter({ hasText: "Saved." })).toBeVisible();
  await expect(save).toHaveAttribute("aria-disabled", "false");
  await expect(save).toBeFocused();
  // Saved as the list spells it
  await expect(page.getByLabel("Timezone")).toHaveValue("Europe/Stockholm");
  expect(writes).toBe(1);
});

// Only a browser has the focus, the keys and the press elsewhere on the page
test("teams are picked in a dropdown, by keyboard, and are found again", async ({ page }) => {
  await logIn(page);
  await expect(page.getByRole("banner").locator("button[aria-expanded]")).toBeVisible();
  await page.evaluate(async () => {
    for (const team of ["Herons", "Otters", "Ravens"]) {
      const answer = await fetch("/api/modules/calendar/events", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          ...{ kind: "event", title: `${team} meet`, team, venue: "", description: "" },
          ...{ starts_at: "2099-01-05T18:00", ends_at: "2099-01-05T19:00" },
          ...{ home: null, away: null, series: null, gathers_at: null },
        }),
      });
      if (!answer.ok) throw new Error(await answer.text());
    }
  });
  // The other tests read the Club calendar as the same user, at the same time:
  // the filter saved here is kept in this page, so that it narrows no one else's
  let saved: unknown = null;
  await page.route("**/api/modules/calendar/filter", (route) => {
    if (route.request().method() !== "PUT") return route.fulfill({ json: { filter: saved } });
    saved = route.request().postDataJSON();
    return route.fulfill({ status: 204 });
  });

  await page.goto("/calendar");
  await page.getByRole("tab", { name: "List" }).click();
  const control = page.getByRole("button", { name: /^Teams/ });
  const list = page.getByRole("dialog", { name: "Teams" });
  await expect(control).toHaveText("All teams");

  await control.focus();
  await page.keyboard.press("Enter");
  await expect(list.getByRole("searchbox")).toBeFocused();
  await page.keyboard.type("OTT");
  await expect(list.getByRole("checkbox")).toHaveCount(1);
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Space");
  await expect(list.getByRole("checkbox", { name: "Otters" })).toBeChecked();
  await expect(page.getByRole("button", { name: "Edit Otters meet" })).toBeVisible();
  await list.getByRole("searchbox").fill("zz");
  await expect(list.getByRole("status")).toHaveText("No match");
  await list.getByRole("searchbox").fill("");
  // Still open: a second one is picked, and its events follow at once
  await list.getByRole("checkbox", { name: "Ravens" }).check();
  await expect(page.getByRole("button", { name: "Edit Ravens meet" })).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(list).toBeHidden();
  await expect(control).toBeFocused();

  await page.reload();
  await expect(control).toHaveText("Otters,Ravens");
  await control.click();
  await list.getByRole("button", { name: "Clear all" }).click();
  await expect(control).toHaveText("All teams");
  await expect(list).toBeVisible();
  await page.getByRole("heading", { name: "Club calendar" }).click();
  await expect(list).toBeHidden();
});

/**
 * The texts of a view that are cut: outside a box that hides what overflows, or
 * a time broken over two lines. Only a browser lays the text out.
 */
const cutTexts = (page: Page) =>
  page.getByRole("tabpanel").evaluate((panel) => {
    const cut: string[] = [];
    const texts = document.createTreeWalker(panel, NodeFilter.SHOW_TEXT);
    for (let node = texts.nextNode(); node; node = texts.nextNode()) {
      const range = document.createRange();
      range.selectNodeContents(node);
      const lines = [...range.getClientRects()];
      if (!lines.length || node.parentElement!.closest(".sr-only")) continue;
      const text = node.textContent!;
      if (/^\d\d:\d\d$/.test(text) && lines.length > 1) cut.push(text);
      for (let box = node.parentElement!; box !== panel; box = box.parentElement!) {
        if (getComputedStyle(box).overflow === "visible") continue;
        const edge = box.getBoundingClientRect();
        const out = lines.some((l) => l.bottom > edge.bottom + 1 || l.right > edge.right + 1);
        if (out) cut.push(text);
      }
    }
    return cut;
  });

// Two games at once, which is where a calendar has the least room
test("the week and the day show two games at the same time whole", async ({ page }) => {
  await logIn(page);
  await expect(page.getByRole("banner").locator("button[aria-expanded]")).toBeVisible();
  const games = [
    ["Skogsby Innebandyklubb", "Norrvikens Idrottsförening"],
    ["Östra Ekebyvik", "Södra Sandarna"],
  ];
  await page.evaluate(async (games) => {
    const now = new Date();
    const today = [now.getFullYear(), now.getMonth() + 1, now.getDate()]
      .map((part) => String(part).padStart(2, "0"))
      .join("-");
    for (const [home, away] of games) {
      const answer = await fetch("/api/modules/calendar/events", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          ...{ kind: "match", title: `${home} - ${away}`, home, away },
          ...{ team: "Herons", venue: "Idrottshallen", description: "" },
          ...{ starts_at: `${today}T10:00`, ends_at: `${today}T11:00` },
          ...{ series: null, gathers_at: null },
        }),
      });
      if (!answer.ok) throw new Error(await answer.text());
    }
  }, games);
  for (const width of [375, 1280]) {
    await page.setViewportSize({ width, height: 900 });
    for (const view of ["Week", "Day"]) {
      await page.goto("/calendar/games");
      await page.getByRole("tab", { name: view }).click();
      for (const [home, away] of games) {
        const title = page.getByRole("tabpanel").getByText(`${home} – ${away}`);
        await expect(title.filter({ visible: true }).first()).toBeVisible();
      }
      expect(await cutTexts(page), `${view} at ${width} px`).toEqual([]);
    }
  }
});
