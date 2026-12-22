import { expect, test } from "vitest";
import { createClient } from "./index";

test("panel fetches /api/panel and returns its tiles", async () => {
  const tile = {
    id: "hello",
    module: "hello",
    title: "Hello",
    description: "A demo tile",
    icon: "hand",
    route: "/hello",
    state: "available",
    enabled: true,
  };
  const fakeFetch: typeof fetch = async (input) =>
    input === "/api/panel"
      ? Response.json({ tiles: [tile] })
      : new Response(null, { status: 404 });

  const panel = await createClient(fakeFetch).panel();

  expect(panel.tiles).toEqual([tile]);
});
