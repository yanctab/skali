import { createClient } from "@skali/client";
import { setLanguage } from "@skali/kit/language";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { pages } from "../../../tiles/hello/frontend/src";

// The static page asks the server for nothing
const client = createClient(async () => new Response());

/** The title and the lead of a page of the hello tile. */
function heading(route: string, language: string) {
  setLanguage(language);
  const html = renderToStaticMarkup(
    h(pages[route], { client, moduleId: "hello", tileId: "hello", params: {} }),
  );
  return [html.match(/<h1[^>]*>([^<]*)</)?.[1], html.match(/<p[^>]*>([^<]*)</)?.[1]];
}

it("has both pages of hello in the chosen language", () => {
  expect(
    ["sv", "en"].map((code) => [heading("/hello", code), heading("/hello/admin", code)]),
  ).toEqual([
    [
      ["Hej", "En hälsning från den här panelen."],
      ["Inställningar för Hej", "Välj vad sidan Hej ska säga."],
    ],
    [
      ["Hello", "A greeting from this panel."],
      ["Hello settings", "Choose what the Hello page says."],
    ],
  ]);
});
