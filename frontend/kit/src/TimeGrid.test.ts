import { createElement as h } from "react";
import { buttons } from "./testButtons";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import * as kit from "./index";

const week = [16, 17, 18, 19, 20, 21, 22].map((day) => `2027-08-${day}`);

const event = (title: string, startsAt: string, endsAt: string, allDay = false) => ({
  id: title,
  title,
  startsAt: `2027-08-${startsAt}:00+02:00`,
  endsAt: `2027-08-${endsAt}:00+02:00`,
  allDay,
  kind: "Practice",
  tone: "neutral" as const,
});

const grid = (...events: ReturnType<typeof event>[]) =>
  renderToStaticMarkup(h(kit.TimeGrid, { days: week, events }));

/** A declaration of the style of the block that is titled so. */
function style(html: string, title: string, property: string): string | undefined {
  const tag = new RegExp(`<div[^>]*title="[^"]*${title}[^"]*"[^>]*>`).exec(html)?.[0] ?? "";
  return new RegExp(`[";]${property}:([^;"]*)`).exec(tag)?.[1];
}

describe("the time grid", () => {
  it("sets events that overlap side by side, and others at full width", () => {
    const html = grid(
      event("Early", "16T10:00", "16T12:00"),
      event("Late", "16T11:00", "16T13:00"),
      event("Alone", "16T15:00", "16T16:00"),
    );
    const placed = ["Early", "Late", "Alone"].map((title) => [
      style(html, title, "left"),
      style(html, title, "width"),
    ]);
    expect(placed).toEqual([
      ["0%", "50%"],
      ["50%", "50%"],
      ["0%", "100%"],
    ]);
  });

  it("puts all-day events and events over more days in the row at the top", () => {
    const html = grid(
      event("Camp", "17T00:00", "20T00:00", true),
      event("Cup", "21T09:00", "22T16:00"),
      event("Night", "18T22:00", "19T00:00"),
    );
    const columns = ["Camp", "Cup", "Night"].map((title) => style(html, title, "grid-column"));
    // The first column is the hours': the night that ends at midnight is no longer than its day
    expect(columns).toEqual(["3 / 6", "7 / 9", undefined]);
  });

  it("shows the list in its place where a week has no room", () => {
    const fallback = h("p", null, "The list");
    const html = renderToStaticMarkup(h(kit.TimeGrid, { days: week, events: [], fallback }));
    expect(html).toContain('<div class="@2xl:hidden"><p>The list</p></div>');
  });

  it("has a button on every hour of every day only where a time can be picked", () => {
    const slots = (onPickTime?: () => void) =>
      renderToStaticMarkup(h(kit.TimeGrid, { days: week, events: [], onPickTime }));
    const named = 'aria-label="Add at 16:00, Wednesday 18 August"';
    expect([
      slots(() => {}).includes(named),
      slots(() => {}).split("<button").length - 1,
      slots().includes("<button"),
    ]).toEqual([true, 7 * 12, false]);
  });

  it("draws more than two side by side as one button that opens their day", () => {
    const events = ["First", "Second", "Third", "Fourth"].map((title) =>
      event(title, "16T17:30", "16T19:00"),
    );
    const html = renderToStaticMarkup(h(kit.TimeGrid, { days: week, events, onPickDay: () => {} }));
    expect([
      html.includes('aria-label="4 events at 17:30, Monday 16 August: show the day"'),
      events.filter(({ title }) => style(html, title, "width") !== undefined),
    ]).toEqual([true, []]);
  });

  it("keeps every event side by side in a day view, however many there are", () => {
    const events = ["First", "Second", "Third", "Fourth"].map((title) =>
      event(title, "16T17:30", "16T19:00"),
    );
    const day = { days: ["2027-08-16"], events, onPickDay: () => {} };
    const html = renderToStaticMarkup(h(kit.TimeGrid, day));
    expect(events.map(({ title }) => style(html, title, "width"))).toEqual(events.map(() => "25%"));
  });

  it("writes the time on a line of its own where two of a week share a day", () => {
    const html = grid(
      event("First", "16T17:30", "16T19:00"),
      event("Second", "16T17:30", "16T19:00"),
      event("Alone", "17T17:30", "17T19:00"),
    );
    const ownLine = /class="mr-1 block [^"]*">17:30</g;
    expect(html.match(ownLine)).toHaveLength(2);
  });

  it("makes two side by side one button where a day's column is too narrow", () => {
    const events = ["First", "Second"].map((title) => event(title, "16T17:30", "16T19:00"));
    const html = renderToStaticMarkup(h(kit.TimeGrid, { days: week, events, onPickDay: () => {} }));
    // The CSS picks one of the two by the width of the column
    expect([
      html.split("@max-[9rem]:hidden").length - 1,
      html.split("@min-[9rem]:hidden").length - 1,
      html.includes('aria-label="2 events at 17:30, Monday 16 August: show the day"'),
    ]).toEqual([2, 1, true]);
  });

  it("makes a button of an event that can be opened, and of no other", () => {
    const opened: string[] = [];
    const events = [
      { ...event("Own", "16T10:00", "16T12:00"), onOpen: () => opened.push("Own") },
      event("Other", "17T10:00", "17T12:00"),
      { ...event("Camp", "18T00:00", "19T00:00", true), onOpen: () => opened.push("Camp") },
    ];
    const found = buttons(kit.TimeGrid({ days: week, events }));
    for (const button of found) button.props.onClick();
    expect([found.map((button) => button.props["aria-label"]), opened]).toEqual([
      [
        "Open Camp, Practice, Wednesday 18 August",
        "Open 10:00, Own, Practice, Monday 16 August",
      ],
      ["Camp", "Own"],
    ]);
  });
});
