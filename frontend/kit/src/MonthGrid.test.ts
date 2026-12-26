import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import * as kit from "./index";
import { buttons } from "./testButtons";

const event = (title: string, day: number, kind = "Practice") => ({
  id: title,
  title,
  startsAt: `2027-08-${day}T18:00:00+02:00`,
  endsAt: `2027-08-${day}T19:00:00+02:00`,
  allDay: false,
  kind,
  tone: kind === "Match" ? ("primary" as const) : ("neutral" as const),
});

const month = (
  events: ReturnType<typeof event>[],
  onPickDay: (day: string) => void = () => {},
) => ({
  month: "2027-08",
  events,
  onPickDay,
});

const many = ["One", "Two", "Three", "Four", "Five"].map((title) => event(title, 16));

/** The markup of one day's cell. */
function cell(html: string, label: string): string {
  const cells = html.split('<div class="relative');
  return cells.find((part) => part.includes(`aria-label="${label}`)) ?? "";
}

describe("the month grid", () => {
  it("has whole weeks from Monday to Sunday", () => {
    const days = buttons(kit.MonthGrid(month([])));
    expect([days.length, days[0]!.props["aria-label"], days.at(-1)!.props["aria-label"]]).toEqual([
      42,
      "Monday 26 July",
      "Sunday 5 September",
    ]);
  });

  it("shows a day's first events and how many more there are", () => {
    const html = cell(renderToStaticMarkup(h(kit.MonthGrid, month(many))), "Monday 16 August");
    const shown = ["One", "Two", "Three", "Four", "+2 more"].map((text) => html.includes(text));
    expect(shown).toEqual([true, true, true, false, true]);
  });

  it("opens a day when it is tapped", () => {
    const picked: string[] = [];
    const days = buttons(kit.MonthGrid(month(many, (day) => picked.push(day))));
    days.find((day) => day.props["aria-label"].startsWith("Monday 16 August"))!.props.onClick();
    expect(picked).toEqual(["2027-08-16"]);
  });

  it("shows a dot for each kind in place of the events where it is narrow", () => {
    const events = [event("One", 16), event("Two", 16), event("Three", 16, "Match")];
    const html = cell(renderToStaticMarkup(h(kit.MonthGrid, month(events))), "Monday 16 August");
    const dots = /<span aria-hidden="true" class="[^"]*@2xl:hidden[^"]*">(.*?)<\/span><\/div>/;
    expect([
      dots.exec(html)?.[1]!.match(/rounded-full/g)?.length,
      /class="hidden [^"]*@2xl:flex/.test(html),
    ]).toEqual([2, true]);
  });

  it("opens an event that can be opened, and the day by a tap elsewhere on it", () => {
    const picked: string[] = [];
    const events = [
      { ...event("Own", 16), onOpen: () => picked.push("Own") },
      event("Other", 16),
    ];
    const found = buttons(kit.MonthGrid(month(events, (day) => picked.push(day))));
    const of16 = found.filter((button) => button.props["aria-label"].includes("16 August"));
    for (const button of of16) button.props.onClick();
    expect([of16.map((button) => button.props["aria-label"]), picked]).toEqual([
      ["Monday 16 August, 2 events", "Open 18:00, Own, Practice, Monday 16 August"],
      ["2027-08-16", "Own"],
    ]);
  });
});
