import { createElement as h, type ReactElement, type ReactNode } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import * as kit from "./index";

/** Every text in an element, and the classes of the element that holds it. */
function texts(node: ReactNode, classes = ""): [string, string][] {
  if (Array.isArray(node)) return node.flatMap((child) => texts(child, classes));
  if (typeof node === "string" || typeof node === "number") return [[String(node), classes]];
  if (!node || typeof node !== "object" || !("props" in node)) return [];
  const { className, children } = (
    node as ReactElement<{ className?: string; children?: ReactNode }>
  ).props;
  return texts(children, className ?? "");
}

describe("figures", () => {
  it("show each count with its label, and set a zero back", () => {
    const shown = texts(
      kit.Figures({
        figures: [
          { label: "Added", value: 3 },
          { label: "Deleted", value: 0 },
        ],
      }),
    );
    const muted = shown.map(([text, classes]) => [text, classes.includes("text-muted")]);
    expect(muted).toEqual([
      ["Added", true],
      ["3", false],
      ["Deleted", true],
      ["0", true],
    ]);
  });

  const figures = (count: number) =>
    Array.from({ length: count }, (_, at) => ({ label: `n${at}`, value: at }));

  it("stand on glass on a dark surface, readable also at zero", () => {
    const markup = renderToStaticMarkup(h(kit.Figures, { figures: figures(3), on: "dark" }));
    expect(markup).not.toContain("text-muted");
    expect(markup.match(/rounded-figure[^"]*glass[^"]*shadow-figure/g)).toHaveLength(3);
  });

  it("are set in the type of figures, three to a row when there are three", () => {
    const three = renderToStaticMarkup(h(kit.Figures, { figures: figures(3) }));
    const four = renderToStaticMarkup(h(kit.Figures, { figures: figures(4) }));
    expect(three).toContain("text-figure font-extrabold");
    expect([three.includes("grid-cols-3"), four.includes("grid-cols-3")]).toEqual([true, false]);
  });
});
