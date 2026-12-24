import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { MemoryRouter } from "react-router";
import { describe, expect, it } from "vitest";
import { GroupsPage } from "./GroupsPage";
import { SessionProvider } from "./session";

describe("the Groups page", () => {
  it("has no Tile access link", () => {
    const router = h(MemoryRouter, null, h(GroupsPage));
    const markup = renderToStaticMarkup(h(SessionProvider, null, router));
    expect(markup).not.toContain("Tile access");
  });
});
