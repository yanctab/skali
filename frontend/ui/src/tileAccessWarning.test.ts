import { type AdminTile, type Grant } from "@skali/client";
import { setLanguage } from "@skali/kit/language";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { MailListWarning } from "./TileEditBox";

const view = (id: string, ...grants: Grant[]) =>
  renderToStaticMarkup(
    createElement(MailListWarning, { tile: { id, grants } as AdminTile }),
  ).replace(/<[^>]*>/g, "");

const warning =
  "Every logged-in user can then mail the post to the whole list and see its addresses.";

describe("the access box of the Weekend post tile", () => {
  it("warns when it is opened to everyone logged in", () => {
    expect(view("weekend-post", "logged_in")).toBe(warning);
  });

  it("warns when it is opened to the public", () => {
    expect(view("weekend-post", "public")).toBe(warning);
  });

  it("says nothing while only groups and single users have it", () => {
    expect(view("weekend-post", { group: "board" }, { user: 2 })).toBe("");
  });

  it("says nothing of another tile", () => {
    expect(view("games", "logged_in", "public")).toBe("");
  });

  it("warns in the language of the panel", () => {
    setLanguage("sv");
    const said = view("weekend-post", "logged_in");
    setLanguage("en");
    expect(said).toBe(
      "Alla inloggade kan då mejla inlägget till hela listan och se adresserna på den.",
    );
  });
});
