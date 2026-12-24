import { createClient } from "@skali/client";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { LookFields, saveLook, type Look } from "../../../tiles/games/frontend/src/post/Look";
import { drawPreview, PreviewView } from "../../../tiles/games/frontend/src/post/Preview";

const look: Look = {
  area_left: 10,
  area_top: 15.5,
  area_width: "45",
  area_height: 70,
  font: "Oswald",
  colour1: "first",
  colour2: "second",
  text_colour: "third",
  team_prefixes: "F, D",
  panel_colour: "fourth",
  panel_opacity: 60,
  opponent_weight: "regular",
  row_spacing: 150,
  heading_size: 140,
  date_weight: "semibold",
};

it("sets the look in fields beside a preview with the list area outlined", async () => {
  const sent: string[] = [];
  const client = createClient(
    async (path, init) => {
      sent.push(`${init?.method} ${String(path)}`);
      return init?.method === "PUT"
        ? Response.json({ reason: "font_unknown" }, { status: 400 })
        : Response.json({ png_base64: "abc", picture_refused: null });
    },
    () => {},
    () => {},
  );

  const drawn = await drawPreview(client, "games", look);
  const refused = await saveLook(client, "games", look);
  const fields = renderToStaticMarkup(h(LookFields, { look, refused, onChange: () => {} }));
  const preview = renderToStaticMarkup(h(PreviewView, { look, ...drawn }));

  const route = "/api/modules/games/admin/weekend-post";
  expect({
    sent,
    numbers: [...fields.matchAll(/type="number"[^>]*value="([^"]*)"/g)].map((found) => found[1]),
    values: ["first", "second", "third", "fourth", "F, D"].every((value) =>
      fields.includes(`value="${value}"`),
    ),
    font: fields.includes('<option value="Oswald" selected="">'),
    said: fields.includes("Choose one of the fonts in the list."),
    picture: preview.includes('src="data:image/png;base64,abc"'),
    outline: preview.includes("left:10%;top:15.5%;width:45%;height:70%"),
  }).toEqual({
    sent: [`POST ${route}/preview`, `PUT ${route}/look`],
    numbers: ["10", "15.5", "45", "70", "140", "150", "60"],
    values: true,
    font: true,
    said: true,
    picture: true,
    outline: true,
  });
});
