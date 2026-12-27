import { createElement as h, Fragment, type ReactElement, type ReactNode } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import * as kit from "./index";
import { buttons } from "./testButtons";

/** Every class an element and what is inside it carry. */
function classes(node: ReactNode): string[] {
  if (Array.isArray(node)) return node.flatMap(classes);
  if (!node || typeof node !== "object" || !("props" in node)) return [];
  const { className, children } = (
    node as ReactElement<{ className?: string; children?: ReactNode }>
  ).props;
  return [...(className?.split(" ") ?? []), ...classes(children)];
}

describe("the rows of a list", () => {
  it("are struck through only when what they tell of is off", () => {
    const row = { lead: "10:00", title: "Home - Away" };
    expect([
      classes(kit.Row({ ...row, struck: true })).includes("line-through"),
      classes(kit.Row(row)).includes("line-through"),
      typeof kit.RowList,
    ]).toEqual([true, false, "function"]);
  });

  it("mute the lead of what is off, which else is in the primary ink", () => {
    const row = { lead: "10:00", title: "Home - Away" };
    const inked = (struck: boolean) =>
      classes(kit.Row({ ...row, struck })).includes("text-primary-ink");
    expect([inked(false), inked(true)]).toEqual([true, false]);
  });
});

describe("a time in a row's lead", () => {
  // The display face gives a colon the width of a digit among even figures
  it("keeps its colon narrow and its figures even, also with more around it", () => {
    const lead = h(Fragment, null, h("span", null, "10:00"), "11:30");
    const markup = renderToStaticMarkup(h(kit.Row, { lead, title: "Home - Away" }));
    const colon = '<span class="normal-nums">:</span>';
    // The lead is a column: a time must stay one part of it, or it breaks at the colon
    expect(markup).toContain(
      `<span><span>10${colon}00</span></span><span>11${colon}30</span></div>`,
    );
  });
});

describe("a second line in a row's lead", () => {
  it("is set small and quietly, in the text face", () => {
    expect(classes(kit.LeadNote({ children: "to 19:00" }))).toEqual([
      "font-body",
      "text-sm",
      "font-normal",
      "text-muted",
    ]);
  });
});

describe("a row that can be opened", () => {
  it("has its title as a button that covers the row and calls onOpen", () => {
    let opened = 0;
    const row = kit.Row({ lead: "10:00", title: "Home - Away", onOpen: () => opened++ });
    const [button, ...others] = buttons(row);
    button!.props.onClick();
    expect([opened, others, String(button!.props.className)]).toEqual([
      1,
      [],
      expect.stringContaining("after:inset-0"),
    ]);
  });
});
