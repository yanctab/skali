import { ArrowLink, Panel } from "@skali/kit";
import { setLanguage } from "@skali/kit/language";
import { createElement as h, type ComponentType } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { MemoryRouter } from "react-router";
import { describe, expect, it, vi } from "vitest";
import { AccountPage } from "./AccountPage";
import { LoginPage } from "./LoginPage";
import { NotFoundPage } from "./NotFoundPage";
import { NotPermittedPage } from "./NotPermittedPage";
import { SessionProvider, useSession } from "./session";
import { SetupPage } from "./SetupPage";

// A test may say who is logged in, which the server would else do
vi.mock("./session", async (original) => {
  const real = await original<typeof import("./session")>();
  return { ...real, useSession: vi.fn(real.useSession) };
});

/** What a page shows at an address, before the server has answered. */
function render(Page: ComponentType, address: string): string {
  const router = h(MemoryRouter, { initialEntries: [address] }, h(Page));
  return renderToStaticMarkup(h(SessionProvider, null, router));
}

/** What the opening tag of a Panel looks like. */
const panel = /^<div class="[^"]*">/.exec(renderToStaticMarkup(h(Panel, null, "x")))![0];

/** The classes of a kit link. */
const arrowLink = /class="[^"]*"/.exec(renderToStaticMarkup(h(ArrowLink, { href: "/" }, "x")))![0];

describe("the login and setup pages", () => {
  it.each([
    ["login", LoginPage, "/login"],
    ["setup", SetupPage, "/setup#secret"],
  ])("put the %s form on a Panel under a heading", (_name, Page, address) => {
    const [, onPanel] = render(Page, address).split(panel);
    expect(onPanel).toMatch(/<h2[^]*<form/);
  });
});

describe("the account page", () => {
  it("puts the password form on a Panel under a heading", () => {
    const session = { user: { id: 1 }, visitor: false } as ReturnType<typeof useSession>;
    vi.mocked(useSession).mockReturnValueOnce(session);
    const [, onPanel] = render(AccountPage, "/account").split(panel);
    expect(onPanel).toMatch(/<h2[^]*<form/);
  });
});

describe("the not-found and not-permitted pages", () => {
  it.each([
    ["not-found", NotFoundPage],
    ["not-permitted", NotPermittedPage],
  ])("lead back to the panel with a kit link: %s", (_name, Page) => {
    const [link] = /<a [^>]*>/.exec(render(Page, "/nowhere"))!;
    expect(link).toContain(arrowLink);
    expect(link).toContain('href="/"');
  });
});

/** What a person reads or hears in the markup: its texts and the texts in its attributes. */
const words = (html: string) =>
  [...html.matchAll(/>([^<]+)<| (?:alt|aria-label|placeholder|title)="([^"]+)"/g)].map(
    (found) => found[1] ?? found[2],
  );

describe("the chosen language", () => {
  it.each([
    ["login", LoginPage, "/login"],
    ["setup", SetupPage, "/setup#secret"],
    ["dead setup link", SetupPage, "/setup"],
    ["account", AccountPage, "/account"],
    ["not-found", NotFoundPage, "/nowhere"],
    ["not-permitted", NotPermittedPage, "/nowhere"],
  ])("leaves no English text on the %s page in Swedish", (_name, Page, address) => {
    const session = { user: { id: 1 }, visitor: false } as ReturnType<typeof useSession>;
    const shown = (language: string) => {
      setLanguage(language);
      if (Page === AccountPage) vi.mocked(useSession).mockReturnValueOnce(session);
      return words(render(Page, address));
    };
    try {
      const english = shown("en");
      expect(shown("sv").filter((text) => english.includes(text))).toEqual([]);
    } finally {
      setLanguage("en");
    }
  });
});
