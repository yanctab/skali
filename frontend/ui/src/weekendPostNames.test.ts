import { createClient } from "@skali/client";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { Picture } from "../../../tiles/calendar/frontend/src/post/Picture";
import { PostRows, type Post } from "../../../tiles/calendar/frontend/src/post/PostRows";
import { writeText } from "../../../tiles/calendar/frontend/src/post/PostText";

const row = {
  id: "7",
  starts_at: "2098-02-08T10:00:00+01:00",
  venue: "Sport Hall",
  host: null,
  opponent: "Northern Harbour Yellow",
  chips: ["P12"],
};
const post: Post = {
  days: [{ date: "2098-02-08", rows: [row, { ...row, id: "9", host: null, opponent: "BK" }] }],
  left_out: { cancelled: 0, all_day: 0 },
  venues_set: true,
};

const nothing = () => {};
const shown = (props: Partial<Parameters<typeof PostRows>[0]>) =>
  renderToStaticMarkup(
    h(PostRows, { post, unticked: new Set<string>(), onTick: nothing, onName: nothing, ...props }),
  );

it("marks the refused row, names the too-wide name and offers the full name to shorten", () => {
  const markup = shown({ refused: { row: "7", side: "away" } });

  expect({
    mark: markup.match(/Too wide</g)?.length,
    named: markup.includes("Northern Harbour Yellow is too wide for the picture."),
    fields: markup.match(/Name in this post/g)?.length,
    prefilled: /<input[^>]*value="Northern Harbour Yellow"/.test(markup),
  }).toEqual({ mark: 1, named: true, fields: 1, prefilled: true });
});

it("shows the shorter name in the row, with its box to change it", () => {
  const markup = shown({ names: { "7": { away: "Harbour" } } });

  expect({
    line: markup.includes(">Harbour</span>"),
    prefilled: /<input[^>]*value="Harbour"/.test(markup),
    marked: markup.includes("Too wide<"),
  }).toEqual({ line: true, prefilled: true, marked: false });
});

it("sends the shorter names of the ticked games with them", async () => {
  const sent: unknown[] = [];
  const client = createClient(
    async (_, init) => {
      sent.push(JSON.parse(String(init?.body)));
      return Response.json({ text: "Games", png_base64: null, picture_refused: null });
    },
    () => {},
    () => {},
  );

  await writeText(client, "calendar", post, new Set(["9"]), {
    "7": { home: "P" },
    "9": { away: "B" },
  });

  expect(sent).toEqual([{ rows: ["7"], names: { "7": { home: "P" } } }]);
});

it("says whose name is too wide in place of the picture", () => {
  const said = (side: "home" | "away") =>
    renderToStaticMarkup(
      h(Picture, {
        png: null,
        reason: "row_too_wide_for_area",
        game: "Saturday 10:00 P12 – North IF",
        side,
      }),
    );

  expect([
    said("home").includes("a shorter one for the home team under Name in this post"),
    said("away").includes("a shorter one for the opponent under Name in this post"),
  ]).toEqual([true, true]);
});
