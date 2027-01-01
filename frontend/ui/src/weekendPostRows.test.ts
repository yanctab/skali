import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { PostRows } from "../../../tiles/calendar/frontend/src/post/PostRows";

const row = {
  starts_at: "2098-02-08T10:00:00+01:00",
  venue: "Sport Hall",
  host: null,
  opponent: null,
  chips: [],
};
const rows = [
  { ...row, id: "1", chips: ["F11"], opponent: "BK" },
  { ...row, id: "2", chips: ["P14"], opponent: "Example Town Sports Association Blue" },
  { ...row, id: "3", chips: ["F11", "P12"] },
  { ...row, id: "4", host: "Example Town", opponent: "BK" },
];
const nothing = () => {};

// Where a narrow row breaks cannot be seen in static markup, so what decides it is read instead
it("breaks every narrow game row after the dash, whatever the names", () => {
  const list = renderToStaticMarkup(
    h(PostRows, {
      post: {
        days: [{ date: "2098-02-08", rows }],
        left_out: { cancelled: 0, all_day: 0 },
        venues_set: true,
      },
      unticked: new Set<string>(),
      onTick: nothing,
      onName: nothing,
    }),
  );
  const items = list.split("<li").slice(1);

  expect(
    items.map((item) => ({
      // The row's own width decides, not the window's
      measured: /^ class="@container /.test(item),
      stacked: item.includes('class="flex flex-col items-start gap-1 @md:flex-row'),
      // The first side ends with the dash, in one box; a host's is in its own text
      together:
        /(F11|P14)<\/span><span>–<\/span><\/span>|Example Town<span class="ml-2">–<\/span><\/span><\/span>/.test(
          item,
        ),
    })),
  ).toEqual(rows.map(() => ({ measured: true, stacked: true, together: true })));
});
