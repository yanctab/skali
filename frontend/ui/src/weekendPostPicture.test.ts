import { createClient } from "@skali/client";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { Picture } from "../../../tiles/calendar/frontend/src/post/Picture";
import type { Post } from "../../../tiles/calendar/frontend/src/post/PostRows";
import { writeText } from "../../../tiles/calendar/frontend/src/post/PostText";

const row = {
  id: "7",
  starts_at: "2098-02-08T10:00:00+01:00",
  venue: "Sport Hall",
  host: null,
  opponent: "North IF",
  chips: ["P12"],
};
const post: Post = {
  days: [{ date: "2098-02-08", rows: [row, { ...row, id: "9" }] }],
  left_out: { cancelled: 0, all_day: 0 },
  venues_set: true,
};

it("shows the picture of the ticked games to download, or why there is none", async () => {
  const refused = { text: "Games", png_base64: null, picture_refused: "too_many_games_for_area" };
  const written = { text: "Games", png_base64: "UE5H", picture_refused: null };
  const client = createClient(
    async (_, init) => {
      const { rows } = JSON.parse(String(init?.body)) as { rows: string[] };
      return Response.json(rows.length === 2 ? refused : written);
    },
    () => {},
    () => {},
  );
  const shown = (png: string | null, reason: string | null) =>
    renderToStaticMarkup(h(Picture, { png, reason }));

  // The text comes with or without a picture
  const both = await writeText(client, "calendar", post, new Set());
  const one = await writeText(client, "calendar", post, new Set(["9"]));
  const drawn = shown("UE5H", null);
  const why = {
    no_background:
      "No background uploaded yet. An admin needs to upload one on the Picture tab of Weekend post settings.",
    too_many_games_for_area: "Too many games for the area: untick some or make the area bigger",
    render_failed: "The picture could not be drawn",
  };

  expect({
    both,
    one,
    drawn: [
      'src="data:image/png;base64,UE5H"',
      'href="data:image/png;base64,UE5H"',
      'download="weekend-post.png"',
      ">Download picture<",
    ].map((is) => drawn.includes(is)),
    refused: Object.entries(why).map(([reason, message]) => {
      const markup = shown(null, reason);
      return [markup.includes(message), markup.includes("<img")];
    }),
  }).toEqual({
    both: refused,
    one: written,
    drawn: [true, true, true, true],
    refused: [
      [true, false],
      [true, false],
      [true, false],
    ],
  });
});

it("names the game that is too wide for the area", () => {
  const markup = renderToStaticMarkup(
    h(Picture, {
      png: null,
      reason: "row_too_wide_for_area",
      game: "Saturday 10:00 P12 – North IF",
    }),
  );

  expect(markup).toContain("The text of Saturday 10:00 P12 – North IF is too wide for the area");
});
