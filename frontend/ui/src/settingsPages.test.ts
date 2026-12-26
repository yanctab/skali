import { createElement as h, type ComponentType } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { MemoryRouter } from "react-router";
import { describe, expect, it } from "vitest";
import { GroupsPage } from "./GroupsPage";
import { McpPage } from "./McpPage";
import { SessionProvider } from "./session";
import { ThemePage } from "./ThemePage";
import { UsersPage } from "./UsersPage";

describe("a settings page", () => {
  it.each<[string, ComponentType]>([
    ["Users", UsersPage],
    ["Groups", GroupsPage],
    ["Theme", ThemePage],
    ["MCP", McpPage],
  ])("says under its title on the band what it is for: %s", (title, Page) => {
    const markup = renderToStaticMarkup(h(SessionProvider, null, h(MemoryRouter, null, h(Page))));
    expect(markup).toMatch(new RegExp(`>${title}</h1></div><p [^>]*>[A-Z][^<]+\\.</p>`));
  });
});
