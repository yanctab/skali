import { createClient } from "@skali/client";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { Background, upload } from "../../../tiles/calendar/frontend/src/post/Background";

const route = "/api/modules/calendar/admin/weekend-post/background";

it("uploads a chosen background, says why one is refused, and previews the stored one", async () => {
  const sent: string[] = [];
  // The server looks at the content, so it can refuse what the page let through
  const client = createClient(
    async (path, init) => {
      sent.push(`${init?.method} ${String(path)}`);
      return sent.length === 1
        ? new Response(null, { status: 204 })
        : Response.json({ reason: "unsupported_image" }, { status: 415 });
    },
    () => {},
    () => {},
  );
  const png = new Blob(["x"], { type: "image/png" });
  const svg = new Blob(["x"], { type: "image/svg+xml" });
  const big = new Blob([new Uint8Array(5 * 1024 * 1024 + 1)], { type: "image/png" });

  const said = [];
  for (const file of [png, png, svg, big]) {
    said.push(await upload(client, "calendar", file));
  }
  const tab = renderToStaticMarkup(h(Background, { client, moduleId: "calendar" }));

  const unsupported = "That file is not a PNG, WebP or JPEG picture. Choose another one.";
  expect({
    said,
    sent,
    field: tab.includes('type="file" accept="image/png,image/webp,image/jpeg"'),
    preview: tab.includes(`src="${route}?v=0"`),
  }).toEqual({
    said: [null, unsupported, unsupported, "That picture is over 5 MB. Choose a smaller one."],
    sent: [`POST ${route}`, `POST ${route}`],
    field: true,
    preview: true,
  });
});
