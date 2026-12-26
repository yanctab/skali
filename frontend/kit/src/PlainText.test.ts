import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import * as kit from "./index";

describe("PlainText", () => {
  it("keeps the lines as written, in the text face and a width that can be read", () => {
    const markup = renderToStaticMarkup(h(kit.PlainText, null, "One\ntwo"));
    expect(markup).toBe(
      '<pre class="max-w-[80ch] font-body break-words whitespace-pre-wrap">One\ntwo</pre>',
    );
  });
});
