/// <reference types="node" />
import { TileGrid } from "@skali/kit";
import { readFileSync } from "node:fs";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";

// The values are those of the approved design (PRD #568)
const styles = readFileSync(new URL("./styles.css", import.meta.url), "utf8");

describe("the panel", () => {
  it("has the accent glow at the top right and the second glow at the foot left", () => {
    expect(styles.replace(/\s+/g, " ")).toMatch(
      /\.panel-glow \{.*circle 26rem at calc\(100% - 4rem\) 2rem.*ellipse 34rem 22rem at 0 100%, var\(--theme-glow-2\)/,
    );
  });

  it("sets its tiles 14px apart, three across from a middle width", () => {
    const grid = renderToStaticMarkup(h(TileGrid, { children: h("li") }));
    expect(grid).toMatch(/<ul class="grid grid-cols-1 gap-3\.5 md:grid-cols-3">/);
  });
});
