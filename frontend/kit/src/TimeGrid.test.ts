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
  it("sets events of a day that overlap side by side where it is wide, else stacked", () => {
    const events = [event("Early", "16T10:00", "16T12:00"), event("Late", "16T11:00", "16T13:00")];
    const html = renderToStaticMarkup(h(kit.TimeGrid, { days: ["2027-08-16"], events }));
    expect([
      // One under the other until the grid has the width, then in a column each
      html.includes('class="relative flex min-w-0 flex-col gap-0.5 @2xl:grid '),
      html.includes("grid-template-columns:repeat(2, minmax(0, 1fr))"),
      events.map(({ title }) => style(html, title, "grid-column")),
      events.map(({ title }) => style(html, title, "grid-row")),
    ]).toEqual([true, true, ["1", "2"], ["1 / 9", "5 / 13"]]);
  });

  it("stacks two of a week that overlap, one under the other, each written out", () => {
    const events = ["First", "Second"].map((title) => event(title, "16T17:30", "16T19:00"));
    const html = renderToStaticMarkup(h(kit.TimeGrid, { days: week, events, onPickDay: () => {} }));
    expect([
      events.filter(({ title }) => style(html, title, "width") !== undefined),
      html.includes("show the day"),
      /First.*Second/.test(html),
    ]).toEqual([[], false, true]);
  });

  it("lets the hours give way to what is written in them, so that nothing is cut", () => {
    const events = [event("Home", "16T10:00", "16T11:00")];
    const html = renderToStaticMarkup(h(kit.TimeGrid, { days: ["2027-08-16"], events }));
    // Four rows an hour from 08:00, each as high as it has to be
    expect([
      html.includes("grid-template-rows:repeat(48, minmax(0.75rem, auto))"),
      // The event's group, not the cell of the hour it starts in
      /class="relative [^"]*" style="grid-column:2;grid-row:9 \/ 13"/.test(html),
      html.includes("overflow-hidden"),
    ]).toEqual([true, true, false]);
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

  it("lists a week by day where seven columns have no room, without a list of its own", () => {
    const html = grid(
      event("Late", "19T17:00", "19T18:00"),
      event("Early", "16T10:00", "16T11:00"),
    );
    const list = html.slice(html.indexOf('<div class="@2xl:hidden">'));
    // A row sets each colon of its time apart
    const found = /Monday 16 August.*>10<.*11:00.*Early.*Thursday 19 August.*>17<.*18:00.*Late/;
    expect([html.includes('<div class="hidden @2xl:block">'), found.test(list)]).toEqual([
      true,
      true,
    ]);
  });

  it("says each mark in full in that list", () => {
    const marked = {
      ...event("Home – Away", "16T10:00", "16T11:00"),
      clash: "no-coach" as const,
      request: { state: "accepted" as const, movesTo: "Sat 18:00" },
    };
    const html = renderToStaticMarkup(h(kit.TimeGrid, { days: week, events: [marked] }));
    const list = html.slice(html.indexOf('<div class="@2xl:hidden">'));
    expect([
      list.includes(">No coach</span>"),
      list.includes('aria-label="Accepted moves to Sat 18:00"'),
    ]).toEqual([true, true]);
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

  it("keeps every event of a day, however many at once, and folds none into a button", () => {
    const events = ["First", "Second", "Third", "Fourth"].map((title) =>
      event(title, "16T17:30", "16T19:00"),
    );
    const day = { days: ["2027-08-16"], events, onPickDay: () => {} };
    const html = renderToStaticMarkup(h(kit.TimeGrid, day));
    expect(events.map(({ title }) => style(html, title, "grid-column"))).toEqual([
      "1",
      "2",
      "3",
      "4",
    ]);
  });

  it("breaks a long word of an event at a syllable, with a hyphen, not anywhere", () => {
    const html = grid(event("Idrottshallen Skogsby", "16T10:00", "16T11:00"));
    const box = /<div class="(relative w-full [^"]*)">/.exec(html)?.[1] ?? "";
    // The last resort, for a word with no syllables known, only breaks what overflows
    expect([/(^| )hyphens-auto( |$)/.test(box), /wrap-anywhere|break-all/.test(box)]).toEqual([
      true,
      false,
    ]);
  });

  it("shows the marks of any event folded into the counting button", () => {
    const events = ["First", "Second", "Third"].map((title) =>
      event(title, "16T17:30", "16T19:00"),
    );
    const last = { ...events[2]!, clash: "clash" as const };
    const html = renderToStaticMarkup(
      h(kit.TimeGrid, { days: week, events: [...events.slice(0, 2), last], onPickDay: () => {} }),
    );
    const button = html.slice(html.indexOf("3 events at 17:30"));
    expect(button.slice(0, button.indexOf("</button>"))).toContain(">Clash</span>");
  });

  it("writes out every event at once in the list by day", () => {
    const events = ["First", "Second", "Third", "Fourth"].map((title) =>
      event(title, "16T17:30", "16T19:00"),
    );
    const html = renderToStaticMarkup(h(kit.TimeGrid, { days: week, events, onPickDay: () => {} }));
    const list = html.slice(html.indexOf('<div class="@2xl:hidden">'));
    expect(/First.*Second.*Third.*Fourth/.test(list)).toBe(true);
  });

  it("holds a team's dot in a box beside its title, so that no line parts them", () => {
    const own = { ...event("Home", "16T10:00", "16T11:00"), colour: 1 as const };
    const html = renderToStaticMarkup(
      h(kit.TimeGrid, { days: week, events: [own], fallback: null }),
    );
    expect(html).toMatch(
      /<span class="flex gap-1[^"]*"><span class="flex h-lh[^>]*><span aria-hidden/,
    );
  });

  it("makes a button of an event that can be opened, and of no other", () => {
    const opened: string[] = [];
    const events = [
      { ...event("Own", "16T10:00", "16T12:00"), onOpen: () => opened.push("Own") },
      event("Other", "17T10:00", "17T12:00"),
      { ...event("Camp", "18T00:00", "19T00:00", true), onOpen: () => opened.push("Camp") },
    ];
    // The buttons of the grid: the list by day has its own
    const found = buttons(kit.TimeGrid({ days: week, events, fallback: null }));
    for (const button of found) button.props.onClick();
    expect([found.map((button) => button.props["aria-label"]), opened]).toEqual([
      ["Open Camp, Practice, Wednesday 18 August", "Open 10:00, Own, Practice, Monday 16 August"],
      ["Camp", "Own"],
    ]);
  });
});
