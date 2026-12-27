import { createClient } from "@skali/client";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { LookFields, saveLook, type Look } from "../../../tiles/calendar/frontend/src/post/Look";
import {
  drawPreview,
  Preview,
  PreviewView,
} from "../../../tiles/calendar/frontend/src/post/Preview";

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
  auto_adjust: false,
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

  const drawn = await drawPreview(client, "calendar", look);
  const { refused } = await saveLook(client, "calendar", look);
  const fields = renderToStaticMarkup(h(LookFields, { look, refused, onChange: () => {} }));
  const preview = renderToStaticMarkup(h(PreviewView, { look, ...drawn }));

  const route = "/api/modules/calendar/admin/weekend-post";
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

/** The labels of the fields for the look with the switch on or off. */
function labels(auto_adjust: boolean) {
  const shown = { ...look, auto_adjust };
  const fields = renderToStaticMarkup(
    h(LookFields, { look: shown, refused: null, onChange: () => {} }),
  );
  return {
    fields,
    // The words of a field's label, and of the switch's
    said: [...fields.matchAll(/class="(?:font-\[650\]|min-w-0 wrap-anywhere)">([^<]*)</g)].map(
      (found) => found[1],
    ),
  };
}

it("shows only what the standard layout leaves open while the switch is on", () => {
  const on = labels(true);
  const off = labels(false);

  expect({
    switched: [on.fields, off.fields].map((fields) =>
      /<input[^>]*role="switch"[^>]*>/.exec(fields)?.[0].includes('checked=""'),
    ),
    on: on.said,
    hint: [on.fields, off.fields].map((fields) => fields.includes("free from 44 % across")),
    off: off.said.length,
  }).toEqual({
    switched: [true, false],
    on: [
      "Adjust to the number of games",
      "Font",
      "Text colour",
      "Teams starting with … get colour 1",
      "Colour 1",
      "Colour 2",
      "Panel colour",
      "Panel opacity",
    ],
    hint: [true, false],
    off: 16,
  });
});

it("says how to correct a refused field that the switch hides", () => {
  const said = [true, false].map((auto_adjust) =>
    renderToStaticMarkup(
      h(LookFields, {
        look: { ...look, auto_adjust },
        refused: "area_out_of_bounds",
        onChange: () => {},
      }),
    ).includes("Turn the switch off to correct it."),
  );

  expect(said).toEqual([true, false]);
});

/** The start of a PNG of this size, in base64. */
function pngOf(width: number, height: number) {
  const number = (value: number) =>
    String.fromCharCode(...[24, 16, 8, 0].map((shift) => (value >> shift) & 255));
  return btoa(`\x89PNG\r\n\x1a\n${number(13)}IHDR${number(width)}${number(height)}`);
}

/** The preview of a picture of this size, as the server answers it. */
async function previewOf(width: number, height: number, auto_adjust: boolean) {
  const client = createClient(
    async () => Response.json({ png_base64: pngOf(width, height), picture_refused: null }),
    () => {},
    () => {},
  );
  const shown = { ...look, auto_adjust };
  const drawn = await drawPreview(client, "calendar", shown);
  return renderToStaticMarkup(h(PreviewView, { look: shown, ...drawn }));
}

it("warns beside the preview when the standard layout is on a background not square", async () => {
  const previews = await Promise.all([
    previewOf(1080, 1350, true),
    previewOf(1080, 1080, true),
    previewOf(1080, 1350, false),
  ]);

  expect(previews.map((preview) => preview.includes("The background is not square"))).toEqual([
    true,
    false,
    false,
  ]);
});

it("outlines both standard areas while the switch is on", async () => {
  const preview = await previewOf(1080, 1080, true);

  expect([...preview.matchAll(/left:[^"]*/g)].map((found) => found[0])).toEqual([
    "left:54%;top:20%;width:42%;height:64%",
    "left:44%;top:10%;width:52%;height:80%",
  ]);
});

it("draws the number of made-up games chosen, from 1 to 12", async () => {
  const sent: unknown[] = [];
  const client = createClient(
    async (_path, init) => {
      sent.push(JSON.parse(String(init?.body)).games);
      return Response.json({ png_base64: null, picture_refused: null });
    },
    () => {},
    () => {},
  );

  await drawPreview(client, "calendar", look, 9);
  const preview = renderToStaticMarkup(
    h(Preview, { client, moduleId: "calendar", look, background: 0 }),
  );

  expect({
    sent,
    choices: [...preview.matchAll(/<option value="(\d+)"/g)].map((found) => Number(found[1])),
    chosen: /<option value="5" selected="">/.test(preview),
  }).toEqual({ sent: [9], choices: [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12], chosen: true });
});
