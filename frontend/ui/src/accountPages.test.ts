import { Panel } from "@skali/kit";
import { createElement as h, type ComponentType } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { MemoryRouter } from "react-router";
import { describe, expect, it } from "vitest";
import { LoginPage } from "./LoginPage";
import { SessionProvider } from "./session";
import { SetupPage } from "./SetupPage";

/** What a page shows at an address, before the server has answered. */
function render(Page: ComponentType, address: string): string {
  const router = h(MemoryRouter, { initialEntries: [address] }, h(Page));
  return renderToStaticMarkup(h(SessionProvider, null, router));
}

/** What the opening tag of a Panel looks like. */
const panel = /^<div class="[^"]*">/.exec(renderToStaticMarkup(h(Panel, null, "x")))![0];

describe("the login and setup pages", () => {
  it.each([
    ["login", LoginPage, "/login"],
    ["setup", SetupPage, "/setup#secret"],
  ])("put the %s form on a Panel under a heading", (_name, Page, address) => {
    const [, onPanel] = render(Page, address).split(panel);
    expect(onPanel).toMatch(/<h2[^]*<form/);
  });
});
