import { createClient } from "@skali/client";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import {
  SetupList,
  setupItems,
  type Setup,
} from "../../../tiles/calendar/frontend/src/post/SetupList";
import { SettingsView } from "../../../tiles/calendar/frontend/src/post/WeekendPostSettingsPage";

const nothing: Setup = { mail: "missing", background: false, home_venues: 0, recipients: 0 };

const drawn = (setup: Setup, isAdmin = true) =>
  renderToStaticMarkup(h(SetupList, { setup, isAdmin, onOpenTab: () => {} }));

/** What is read, without the markup. */
const read = (markup: string) => markup.replace(/<[^>]+>/g, "|").replace(/\|+/g, "|");

it("says of each item that it is missing, and what follows from that", () => {
  const said = read(drawn(nothing));

  expect(said).toContain("Before the first post|0 of 4 done|");
  for (const item of [
    "Mail server|Missing: no mail can be sent|",
    "Background|Missing: no picture can be drawn|",
    "Home venues|Missing: no game counts as a home game|",
    "Recipients|Missing: nobody to mail the post to|",
  ]) {
    expect(said).toContain(item);
  }
});

it("says of each item that is done how it is, and a test inbox is not done", () => {
  const said = read(drawn({ mail: "test_inbox", background: true, home_venues: 2, recipients: 1 }));

  expect(said).toContain("3 of 4 done|");
  for (const item of [
    "Mail server|Test inbox: nobody gets the mail|",
    "Background|Uploaded|",
    "Home venues|2 venues|",
    "Recipients|1 address|",
  ]) {
    expect(said).toContain(item);
  }
});

it("links a missing mail server to the General page for an admin only", () => {
  const admin = drawn(nothing);
  const other = drawn(nothing, false);

  expect({
    admin: admin.includes('href="/admin/general"'),
    other: [other.includes("href="), other.includes("An admin sets up mail on the General page.")],
  }).toEqual({ admin: true, other: [false, true] });
});

it("sends each other missing item to its tab", () => {
  const fixes = setupItems(nothing, true).map(({ fix }) => fix && "tab" in fix && fix.tab);
  const buttons = [...drawn(nothing).matchAll(/<button[^>]*><span>([^<]*)</g)].map(
    (button) => button[1],
  );

  expect([fixes, buttons]).toEqual([
    [false, "picture", "text", "mail"],
    ["Upload a background", "Add venues", "Add recipients"],
  ]);
});

const everything: Setup = { mail: "configured", background: true, home_venues: 2, recipients: 14 };

const page = (setup: Setup) => {
  const client = createClient(
    async () => Response.json({}),
    () => {},
    () => {},
  );
  return renderToStaticMarkup(
    h(SettingsView, {
      client,
      moduleId: "calendar",
      setup,
      isAdmin: true,
      failed: false,
      selected: "picture",
      onSelect: () => {},
      onChanged: () => {},
    }),
  );
};

/** What each tab is called, with what is said of it. */
const tabs = (markup: string) =>
  [...markup.matchAll(/<button[^>]*role="tab"[^>]*>(.*?)<\/button>/g)].map((tab) =>
    tab[1].replace(/<[^>]+>/g, ""),
  );

it("has a dot on each tab that something is missing on, and none for the mail server", () => {
  const marked = page({ ...everything, mail: "missing", background: false, recipients: 0 });

  expect(tabs(marked)).toEqual([
    "Picture, something is missing",
    "Text and venues",
    "Recipients and weekly mail, something is missing",
  ]);
});

it("folds to one line with four done marks when all is done", () => {
  const said = read(drawn(everything));

  expect(said).toContain("Everything is set up|Mail server|Background|Home venues|Recipients|");
  expect(said).not.toContain("Before the first post");
});

it("stands first on the page, before the tabs' views", () => {
  const [, content] = page(everything).split("data-page-body");

  expect(content.indexOf("Everything is set up")).toBeGreaterThan(-1);
  expect(content.indexOf("Everything is set up")).toBeLessThan(content.indexOf('role="tabpanel"'));
});
