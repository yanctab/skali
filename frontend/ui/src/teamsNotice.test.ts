import { setLanguage } from "@skali/kit/language";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { Said } from "../../../tiles/teams/frontend/src/TeamsTab";
import { teamsTexts } from "../../../tiles/teams/frontend/src/texts";

const shown = (said: string | null, refused: string | null = null) =>
  renderToStaticMarkup(h(Said, { said, refused }));

describe.each(["en", "sv"])("what is said after an action, in %s", (language) => {
  const words = (of: () => string) => {
    setLanguage(language);
    try {
      return of();
    } finally {
      setLanguage("en");
    }
  };

  it("stays in view at the foot of the screen, wherever the action was", () => {
    const done = words(() => teamsTexts.userLinked("Kim Sample"));
    expect(shown(done)).toMatch(/^<div class="sticky bottom-4[^"]*"><div role="status">/);
    expect(shown(done)).toContain(done);
  });

  it("stays there when it was refused too", () => {
    const refused = words(() => teamsTexts.teamGone("Youth Red"));
    expect(shown(null, refused)).toMatch(/^<div class="sticky bottom-4[^"]*">.*role="alert"/);
    expect(shown(null, refused)).toContain(refused);
  });
});

it("takes no room while there is nothing to say, and is there to be heard filling", () => {
  expect(shown(null)).toBe('<div class="sr-only"><div role="status"></div></div>');
});
