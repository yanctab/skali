import { createElement as h, type ComponentType } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { MemoryRouter } from "react-router";
import { describe, expect, it } from "vitest";
import { GroupsPage } from "./GroupsPage";
import { SessionProvider } from "./session";
import { UsersPage } from "./UsersPage";

describe("the form sections of the users and groups pages", () => {
  it.each<[string, ComponentType]>([
    ["Invite a user", UsersPage],
    ["Create a group", GroupsPage],
  ])("is labelled by its heading: %s", (heading, Page) => {
    const markup = renderToStaticMarkup(h(SessionProvider, null, h(MemoryRouter, null, h(Page))));
    const id = /<section aria-labelledby="([^"]+)"/.exec(markup)?.[1];
    expect(markup).toContain(`<h2 id="${id}"`);
    expect(markup.split(`<h2 id="${id}"`)[1]).toMatch(new RegExp(`^[^>]*>${heading}</h2>`));
  });
});
