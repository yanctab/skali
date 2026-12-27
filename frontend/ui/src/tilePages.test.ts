// The layout of the tiles' pages: a lead under the title, content that begins
// with a panel (which then overlaps the band), and an icon beside each panel's title
import { createClient } from "@skali/client";
import { createElement as h, type ComponentType } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { MemoryRouter } from "react-router";
import { describe, expect, it } from "vitest";
import {
  CalendarPage,
  GameSchedulePage,
  TeamCalendarPage,
} from "../../../tiles/calendar/frontend/src/CalendarPage";
import { Background } from "../../../tiles/calendar/frontend/src/post/Background";
import { LookSection } from "../../../tiles/calendar/frontend/src/post/LookSection";
import { SaveSample } from "../../../tiles/calendar/frontend/src/post/SaveSample";
import { Templates } from "../../../tiles/calendar/frontend/src/post/Templates";
import { Venues } from "../../../tiles/calendar/frontend/src/post/Venues";
import { WeekendPostPage } from "../../../tiles/calendar/frontend/src/post/WeekendPostPage";
import { SourceList } from "../../../tiles/calendar/frontend/src/Sources";
import { SyncPage } from "../../../tiles/calendar/frontend/src/SyncPage";
import { AdminPage as ContextAdmin } from "../../../tiles/context/frontend/src/AdminPage";
import { CrawlStatus } from "../../../tiles/context/frontend/src/CrawlStatus";
import { DocumentsTab } from "../../../tiles/context/frontend/src/DocumentsTab";
import { Reader } from "../../../tiles/context/frontend/src/Reader";
import { SameName } from "../../../tiles/context/frontend/src/SameName";
import { SearchPage } from "../../../tiles/context/frontend/src/SearchPage";
import { SourceForm as WebsiteForm } from "../../../tiles/context/frontend/src/SourceForm";
import { AdminPage as HelloAdmin } from "../../../tiles/hello/frontend/src/AdminPage";
import { GreetingPage } from "../../../tiles/hello/frontend/src/GreetingPage";
import { AdminPage as TeamsAdmin } from "../../../tiles/teams/frontend/src/AdminPage";
import { SourceForm as TeamListForm } from "../../../tiles/teams/frontend/src/SourceForm";
import { SyncStatus } from "../../../tiles/teams/frontend/src/SyncStatus";
import { TeamList, TeamsPage } from "../../../tiles/teams/frontend/src/TeamsPage";
import { Roster, type AdminTeam } from "../../../tiles/teams/frontend/src/TeamsTab";
import { LoginPage } from "./LoginPage";
import { SessionProvider } from "./session";

const client = createClient(
  async () => Response.json({}),
  () => {},
  () => {},
);
const page = { client, moduleId: "any", tileId: "any", params: {} };

const render = <P extends object>(component: ComponentType<P>, props: P) =>
  renderToStaticMarkup(h(component, props));

/** Whether a panel comes before anything else, however many wrappers are around it. */
const leadsWithPanel = (markup: string) =>
  /^(<[a-z][^>]*>)*?<(div|span) class="kit-panel /.test(markup);

/** What stands as a page's content, under the band. */
const body = (markup: string) => markup.replace(/^.*?<div data-page-body="true"[^>]*>/, "");

const team = (over: Partial<AdminTeam>): AdminTeam => ({
  id: 1,
  name: "Youth Red",
  group: "Youth",
  status: "active",
  manual: false,
  coaches: [],
  practices: [],
  ...over,
});

const roster = (teams: AdminTeam[], editing: "add" | null = null) =>
  render(Roster, {
    teams,
    editing,
    onEdit() {},
    onSave: async () => null,
    onSaveEntry: async () => null,
    onDeleteEntry() {},
    onRemove() {},
    onKeep() {},
    onRestore() {},
  });

const website = {
  start_url: "",
  other_urls: [],
  sections: [],
  excludes: [],
  pause_ms: 1000,
  max_pages: 10,
  user_agent: "",
  content_ids: [],
  cut_at: [],
  remove: [],
};

const teamSource = { address: "", coach_headings: [], other_headings: [], pause_ms: 1500 };

describe("a tile's page", () => {
  it.each<[string, ComponentType<typeof page>]>([
    ["Club calendar", CalendarPage],
    ["Team calendar", TeamCalendarPage],
    ["Game schedule", GameSchedulePage],
    ["Sync calendar", SyncPage],
    ["Weekend post", WeekendPostPage],
    ["Context settings", ContextAdmin],
    ["Context search", SearchPage],
    ["Teams", TeamsPage],
    ["Teams settings", TeamsAdmin],
    ["Hello", GreetingPage],
    ["Hello settings", HelloAdmin],
  ])("says under its title on the band what it is for: %s", (title, Page) => {
    expect(render(Page, page)).toMatch(new RegExp(`>${title}</h1><p [^>]*>[A-Z][^<]+\\.</p>`));
  });
});

describe("the content of a tile's page begins with a panel", () => {
  it.each<[string, () => string]>([
    ["Hello", () => body(render(GreetingPage, page))],
    ["Hello settings", () => body(render(HelloAdmin, page))],
    ["Teams, under its groups", () => render(TeamList, { teams: [team({})] })],
    ["Teams settings, the teams", () => roster([team({})])],
    ["Teams settings, no team yet", () => roster([])],
    ["Context settings, documents", () => render(DocumentsTab, { client, moduleId: "context" })],
    [
      "a page of the library",
      () =>
        render(Reader, { client, moduleId: "context", path: "/pages/1", back: "Back", close() {} }),
    ],
  ])("%s", (_, markup) => {
    expect(leadsWithPanel(markup())).toBe(true);
  });
});

/** The titles that head a panel's part, and those of them with a chip before. */
const headings = (markup: string) => ({
  titles: markup.match(/<h2 /g)?.length ?? 0,
  chips:
    markup.match(
      /<span aria-hidden="true" class="[^"]*size-10[^"]*"><svg(?:(?!<\/span>).)*<\/span><h2 /g,
    )?.length ?? 0,
});

describe("the panels of the settings pages and the login page have their icon", () => {
  it.each<[string, () => string, number]>([
    [
      "Log in",
      () => renderToStaticMarkup(h(SessionProvider, null, h(MemoryRouter, null, h(LoginPage)))),
      1,
    ],
    ["Context settings, documents", () => render(DocumentsTab, { client, moduleId: "context" }), 1],
    [
      "Context settings, the website",
      () => render(WebsiteForm, { source: website, save: async () => website }),
      4,
    ],
    [
      "Teams settings, the teams",
      () =>
        roster(
          [team({}), team({ id: 2, status: "removed" }), team({ id: 3, status: "delisted" })],
          "add",
        ),
      5,
    ],
    [
      "Teams settings, the team list",
      () =>
        render(TeamListForm, {
          source: teamSource,
          save: async () => teamSource,
          crawledTeams: async () => 0,
        }),
      3,
    ],
    [
      "Teams settings, the sync",
      () =>
        render(SyncStatus, {
          client,
          moduleId: "teams",
          hasSource: false,
          teams: [],
          reload: async () => {},
        }),
      1,
    ],
    [
      "Calendar settings, the sources",
      () =>
        render(SourceList, {
          sources: [
            { id: 1, name: "Club", url: "", team: null, sync_daily: true, events: 0 } as never,
          ],
          save: async () => {},
          remove: async () => {},
        }),
      1,
    ],
    ["Context settings, the crawl", () => render(CrawlStatus, { client, moduleId: "context" }), 1],
    [
      "Context settings, two files of one name",
      () =>
        render(SameName, { fileName: "a.md", documents: [], replace() {}, add() {}, cancel() {} }),
      1,
    ],
    [
      "Weekend post settings, the background",
      () => render(Background, { client, moduleId: "calendar" }),
      1,
    ],
    [
      "Weekend post settings, the look",
      () => render(LookSection, { client, moduleId: "calendar", background: 0 }),
      1,
    ],
    [
      "Weekend post settings, the sample",
      () => render(SaveSample, { client, moduleId: "calendar" }),
      1,
    ],
    [
      "Weekend post settings, the templates",
      () => render(Templates, { client, moduleId: "calendar" }),
      1,
    ],
    [
      "Weekend post settings, the venues",
      () => render(Venues, { client, moduleId: "calendar" }),
      1,
    ],
    ["Hello settings", () => render(HelloAdmin, page), 1],
  ])("%s", (_, markup, titles) => {
    expect(headings(markup())).toEqual({ titles, chips: titles });
  });
});
