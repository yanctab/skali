import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { FormField, TextArea, TextInput } from "./index";

const input = h(TextInput);

describe("FormField", () => {
  it("shows label, muted hint and error, and tells the control about them", () => {
    const markup = renderToStaticMarkup(
      h(FormField, { label: "Year", hint: "Four digits", error: "Too early", children: input }),
    );
    expect(markup).toMatch(/<label[^>]*>.*Year.*<input.*<\/label>/);
    const hint = /<p id="([^"]+)" class="[^"]*text-muted[^"]*">Four digits<\/p>/.exec(markup);
    const error = /<p id="([^"]+)" class="[^"]*text-danger[^"]*">Too early<\/p>/.exec(markup);
    expect(markup).toContain('aria-invalid="true"');
    expect(markup).toContain(`aria-describedby="${hint?.[1]} ${error?.[1]}"`);

    // Nothing to say, nothing said
    const plain = renderToStaticMarkup(h(FormField, { label: "Year", children: input }));
    expect(plain).not.toMatch(/<p[ >]| aria-(invalid|describedby)="/);
  });

  it("names the control by the label's words alone, whatever the control holds", () => {
    const box = h(TextArea, { defaultValue: "Such a line" });
    const markup = renderToStaticMarkup(h(FormField, { label: "Remove", children: box }));
    const named = /<textarea[^>]* aria-labelledby="([^"]+)"/.exec(markup)?.[1];
    expect(markup).toContain(`<span id="${named}" class="font-semibold">Remove</span>`);
  });
});
