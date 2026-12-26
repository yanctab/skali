import type { TilePageProps } from "@skali/kit";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { pages } from "../../../tiles/calendar/frontend/src";

it("opens the game schedule as a list whose kinds are only match and cup", () => {
  // Rendered without effects, so nothing is read: the client is never used
  const props = { client: {}, moduleId: "calendar", tileId: "games", params: {} };
  const html = renderToStaticMarkup(h(pages["/calendar/games"]!, props as TilePageProps));
  const offered = ["Game schedule", "Match", "Cup", "Practice", "Event"].map((text) =>
    html.includes(`${text}<`),
  );
  expect(offered).toEqual([true, true, true, false, false]);
});

it("has no switch for club events, as the club calendar has", () => {
  const html = (route: string) => {
    const props = { client: {}, moduleId: "calendar", tileId: "games", params: {} };
    return renderToStaticMarkup(h(pages[route]!, props as TilePageProps));
  };
  const offered = ["/calendar/games", "/calendar"].map((route) =>
    html(route).includes("Show club events"),
  );
  expect(offered).toEqual([false, true]);
});
