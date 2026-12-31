import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { PostRows, type Post } from "../../../tiles/calendar/frontend/src/post/PostRows";
import { VenuesView } from "../../../tiles/calendar/frontend/src/post/Venues";

const row = {
  id: "7+8",
  starts_at: "2098-02-08T10:00:00+01:00",
  venue: "Sport Hall",
  host: null,
  opponent: null,
  chips: ["F11", "P12"],
};
const post: Post = {
  days: [
    {
      date: "2098-02-08",
      rows: [row, { ...row, id: "9", chips: ["P14"], host: null, opponent: "BK" }],
    },
  ],
  left_out: { cancelled: 0, all_day: 1 },
  venues_set: true,
};

const nothing = () => {};
const shown = (of: Post) =>
  renderToStaticMarkup(
    h(PostRows, { post: of, unticked: new Set<string>(), onTick: nothing, onName: nothing }),
  );

it("shows the saved and the coming venues, and the games ticked or why there are none", () => {
  const venues = renderToStaticMarkup(
    h(VenuesView, {
      text: "Sport Hall\nGym",
      coming: [{ venue: "Away Arena", count: 3 }],
      saving: false,
      said: null,
      failed: false,
      onText: nothing,
      onSave: nothing,
    }),
  );
  const list = shown(post);
  const none = shown({ ...post, days: [] });
  const unset = shown({ ...post, days: [], venues_set: false });

  expect({
    venues: [">Sport Hall\nGym</textarea>", "Away Arena", ">3<"].map((is) => venues.includes(is)),
    ticked: list.match(/<input[^>]*checked=""/g)?.length,
    list: ["10:00", "F11", "P12", "BK", "1 cup game left out"].map((is) => list.includes(is)),
    none: none.includes("No home games at our venues this weekend"),
    unset: [
      unset.includes(
        "No home venues are set yet. An admin adds them on the Text and venues tab of Weekend post settings.",
      ),
      unset.includes("No home games"),
    ],
  }).toEqual({
    venues: [true, true, true],
    ticked: 2,
    list: [true, true, true, true, true],
    none: true,
    unset: [true, false],
  });
});

it("shows no empty team on a game without one", () => {
  const list = shown({ ...post, days: [{ date: "2098-02-08", rows: [{ ...row, chips: [] }] }] });
  const opponent = shown({
    ...post,
    days: [{ date: "2098-02-08", rows: [{ ...row, chips: [], host: null, opponent: "BK" }] }],
  });

  expect([list, opponent].map((page) => page.includes(">–<"))).toEqual([false, false]);
});
