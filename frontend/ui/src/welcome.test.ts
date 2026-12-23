import type { Panel } from "@skali/client";
import { Eyebrow } from "@skali/kit";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { Welcome } from "./PanelPage";

describe("the panel's welcome", () => {
  it("draws its label as the kit's eyebrow on a dark surface", () => {
    const panel = { label: "Members", heading: null, description: null } as Panel;
    const eyebrow = renderToStaticMarkup(h(Eyebrow, { on: "dark", children: "Members" }));
    expect(renderToStaticMarkup(h(Welcome, { panel }))).toContain(eyebrow);
  });
});
