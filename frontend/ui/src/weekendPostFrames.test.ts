import { createClient } from "@skali/client";
import { PictureFrame } from "@skali/kit";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { Background } from "../../../tiles/calendar/frontend/src/post/Background";
import type { Look } from "../../../tiles/calendar/frontend/src/post/Look";
import { Picture } from "../../../tiles/calendar/frontend/src/post/Picture";
import { PreviewView } from "../../../tiles/calendar/frontend/src/post/Preview";
import { SampleView } from "../../../tiles/calendar/frontend/src/post/Sample";

it("frames the background, the picture, the preview and the sample alike", () => {
  const client = createClient(
    async () => Response.json({}),
    () => {},
    () => {},
  );
  const frame = renderToStaticMarkup(h(PictureFrame, { children: "|" })).split("|")[0];
  const look = {
    area_left: 10,
    area_top: 10,
    area_width: 50,
    area_height: 50,
    auto_adjust: false,
  } as Look;
  const pictures = [
    h(Background, { client, moduleId: "calendar" }),
    h(Picture, { png: "UE5H", reason: null }),
    h(PreviewView, { look, image: "data:", problem: null, stretched: false }),
    h(SampleView, { moduleId: "calendar", missing: false, onMissing: () => {} }),
  ];

  expect(
    pictures.map((picture) => renderToStaticMarkup(picture).includes(`${frame}<img`)),
  ).toEqual([true, true, true, true]);
});
