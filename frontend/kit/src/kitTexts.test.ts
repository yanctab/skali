import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { beforeAll, describe, expect, it } from "vitest";
import * as kit from "./index";
import { setLanguage } from "./language";

const event = {
  id: 1,
  title: "A-lag",
  startsAt: "2027-08-16T17:30:00+02:00",
  endsAt: "2027-08-16T19:00:00+02:00",
  allDay: false,
  kind: "Träning",
  tone: "neutral" as const,
  struck: true,
  onOpen() {},
};

describe("the kit's texts in Swedish", () => {
  beforeAll(() => setLanguage("sv"));

  it("names the dialog's and the copy field's buttons", () => {
    const html = renderToStaticMarkup(
      h(
        "div",
        null,
        h(kit.ConfirmDialog, { confirmLabel: "OK", onConfirm() {}, onCancel() {}, children: "x" }),
        h(kit.CopyField, { label: "Länk", value: "x" }),
      ),
    );
    for (const word of ["Avbryt", "Kopiera", "Kopierat"]) expect(html).toContain(`>${word}<`);
  });

  it("writes the time grid's", () => {
    const all = [1, 2, 3].map((id) => ({ ...event, id }));
    const camp = { ...event, id: 4, allDay: true, onOpen: undefined };
    const html = renderToStaticMarkup(
      h(kit.TimeGrid, {
        days: ["2027-08-16", "2027-08-17"],
        events: [...all, camp],
        today: "2027-08-16",
        onPickTime() {},
        onPickDay() {},
      }),
    );
    for (const words of [
      "Heldag",
      "i dag",
      "3 aktiviteter",
      "Lägg till kl. 16:00, måndag 16 augusti",
      "3 aktiviteter kl. 17:30, måndag 16 augusti: visa dagen",
      "Inställd",
    ]) {
      expect(html).toContain(words);
    }
  });

  it("writes the month grid's", () => {
    const html = renderToStaticMarkup(
      h(kit.MonthGrid, {
        month: "2027-08",
        events: [event, { ...event, id: 2 }],
        today: "2027-08-16",
        limit: 1,
        onPickDay() {},
      }),
    );
    for (const words of [
      "måndag 16 augusti, i dag, 2 aktiviteter",
      "+1 fler",
      "Öppna 17:30, A-lag, Träning, Inställd, måndag 16 augusti",
    ]) {
      expect(html).toContain(words);
    }
  });

  it("says how many more are picked than the one named", () => {
    const names = ["A-lag", "B-lag", "C-lag"];
    const html = renderToStaticMarkup(
      h(kit.MultiSelect, {
        label: "Lag",
        empty: "Alla",
        options: names,
        picked: names,
        onPick() {},
      }),
    );
    expect(html).toContain(">och 2 till<");
  });
});
