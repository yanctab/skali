import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { Tabs } from "./index";

it("shows every tab on a narrow screen, on more lines rather than out of sight", () => {
  const tabs = [
    { id: "picture", label: "Picture", content: "" },
    { id: "mail", label: "Recipients and weekly mail", content: "" },
  ];

  const markup = renderToStaticMarkup(h(Tabs, { label: "Settings", tabs }));
  const classes = /role="tablist"[^>]*class="([^"]*)"/.exec(markup)![1].split(" ");

  expect([classes.includes("flex-wrap"), classes.includes("overflow-x-auto")]).toEqual([
    true,
    false,
  ]);
});
