import { setLanguage } from "@skali/kit/language";
import { afterEach, expect, it } from "vitest";
import { bySection } from "../../../tiles/context/frontend/src/PagesTab";

afterEach(() => setLanguage("en"));

const page = (id: number, section: string, title: string) => ({
  id,
  section,
  title,
  url: "",
  fetched: "",
  changed: "",
  uploaded: false,
  status: "current" as const,
});

it("sorts the library's sections and pages in the chosen language", () => {
  setLanguage("sv");
  const sorted = bySection([
    page(1, "Övrigt", "Kiosk"),
    page(2, "Arena", "Öppettider"),
    page(3, "Arena", "Zoner"),
    page(4, "Åka hit", "Parkering"),
  ]);
  expect(sorted.map(([section, pages]) => [section, pages.map(({ title }) => title)])).toEqual([
    ["Arena", ["Zoner", "Öppettider"]],
    ["Åka hit", ["Parkering"]],
    ["Övrigt", ["Kiosk"]],
  ]);
});
