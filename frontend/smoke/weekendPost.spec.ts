import { expect, logIn, test } from "./fixtures";

// The weekend post, in what only a browser does: where a narrow row wraps.
test.use({ viewport: { width: 375, height: 800 } });

const hosts = ["Example Town", "Example Town and Northern Villages Floorball Club"];

test("the dash stays with a host name that wraps at 375 px", async ({ page }) => {
  await logIn(page);
  await expect(page.getByRole("banner").locator("button[aria-expanded]")).toBeVisible();
  // The games of the test's own, as no seeded game has a host
  await page.route("**/api/modules/calendar/weekend-post", (route) =>
    route.fulfill({
      json: {
        days: [
          {
            date: "2098-02-08",
            rows: hosts.map((host, id) => ({
              id: String(id),
              starts_at: "2098-02-08T10:00:00",
              venue: "Sport Hall",
              host,
              opponent: "BK",
              chips: [],
            })),
          },
        ],
        left_out: { cancelled: 0, all_day: 0 },
        venues_set: true,
      },
    }),
  );
  await page.goto("/calendar/weekend-post");
  await page.getByRole("button", { name: "Generate" }).click();

  const rows = page.getByRole("listitem").filter({ hasText: "Sport Hall" });
  await expect(rows).toHaveCount(hosts.length);
  // Where the dash is drawn, measured from the last letter of the name
  const drawn = await Promise.all(
    hosts.map((host, id) =>
      rows.nth(id).evaluate((row, host) => {
        const walker = document.createTreeWalker(row, NodeFilter.SHOW_TEXT);
        const letters: { letter: string; node: Node; offset: number }[] = [];
        for (let node = walker.nextNode(); node; node = walker.nextNode()) {
          [...(node.textContent ?? "")].forEach((letter, offset) =>
            letters.push({ letter, node, offset }),
          );
        }
        const text = letters.map(({ letter }) => letter).join("");
        const box = (at: number) => {
          const range = document.createRange();
          range.setStart(letters[at].node, letters[at].offset);
          range.setEnd(letters[at].node, letters[at].offset + 1);
          return range.getBoundingClientRect();
        };
        const first = box(text.indexOf(host));
        const last = box(text.indexOf(host) + host.length - 1);
        const dash = box(text.indexOf("–"));
        return {
          wraps: last.top > first.top,
          sameLine: Math.abs(dash.top - last.top) < 2,
          gap: Math.round(dash.left - last.right),
        };
      }, host),
    ),
  );

  expect(drawn).toEqual([
    { wraps: false, sameLine: true, gap: 8 },
    { wraps: true, sameLine: true, gap: 8 },
  ]);
});
