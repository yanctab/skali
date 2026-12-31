import { createClient } from "@skali/client";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import type { Post } from "../../../tiles/calendar/frontend/src/post/PostRows";
import { PostText, writeText } from "../../../tiles/calendar/frontend/src/post/PostText";
import { saveTemplates, TemplatesView } from "../../../tiles/calendar/frontend/src/post/Templates";

const row = {
  id: "7+8",
  starts_at: "2098-02-08T10:00:00+01:00",
  venue: "Sport Hall",
  host: null,
  opponent: null,
  chips: ["F11", "P12"],
};
const post: Post = {
  days: [{ date: "2098-02-08", rows: [row, { ...row, id: "9" }] }],
  left_out: { cancelled: 0, all_day: 0 },
  venues_set: true,
};
const templates = { post_template: "{days}", line_template: "{score}", day_template: "{day}" };
const nothing = () => {};

it("edits the three templates, and writes the ticked games into a box to edit and copy", async () => {
  const sent: string[] = [];
  const client = createClient(
    async (path, init) => {
      sent.push(`${init?.method} ${String(path)} ${String(init?.body)}`);
      if (init?.method === "PUT") {
        return Response.json({ reason: "line_placeholder_unknown" }, { status: 400 });
      }
      return sent.length === 1
        ? Response.json({ text: "Games" })
        : Response.json({ reason: "rows_changed" }, { status: 409 });
    },
    () => {},
    () => {},
  );

  // The second game is unticked, then none is left to write about
  const written = await writeText(client, "calendar", post, new Set(["9"]));
  const changed = await writeText(client, "calendar", post, new Set());
  const none = await writeText(client, "calendar", post, new Set(["7+8", "9"]));
  const shown = { post_template: "", line_template: "", day_template: "" };
  const refused = await saveTemplates(client, "calendar", shown, templates);
  const fields = renderToStaticMarkup(
    h(TemplatesView, {
      templates,
      saving: false,
      said: null,
      refused,
      failed: false,
      onChange: nothing,
      onSave: nothing,
    }),
  );
  const box = renderToStaticMarkup(h(PostText, { text: "Games\n10:00", onText: nothing }));

  const render = "POST /api/modules/calendar/weekend-post/render";
  const settings = "PUT /api/modules/calendar/admin/weekend-post/settings";
  expect({
    written: [written, changed, none],
    sent,
    refused,
    fields: [">{days}</textarea>", ">{score}</textarea>", ">{day}</textarea>"].map((is) =>
      fields.includes(is),
    ),
    said: fields.includes("The game line has a placeholder that does not exist"),
    box: [">Games\n10:00</textarea>", ">Copy text<", "readOnly"].map((is) => box.includes(is)),
  }).toEqual({
    written: [{ text: "Games" }, "rows_changed", null],
    sent: [
      `${render} {"rows":["7+8"]}`,
      `${render} {"rows":["7+8","9"]}`,
      `${settings} ${JSON.stringify(templates)}`,
    ],
    refused: "line_placeholder_unknown",
    fields: [true, true, true],
    said: true,
    box: [true, true, false],
  });
});
