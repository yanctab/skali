import type { ReactElement, ReactNode } from "react";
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
});
