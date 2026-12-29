import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { Chips, suggested, Suggestions } from "./CoachChips";
import { onDismiss, PaneLayout } from "./DetailPane";
import * as kit from "./index";
import { buttons } from "./testButtons";

/** The words of some markup, as one run. */
const words = (html: string) =>
  html
    .replace(/<[^>]+>/g, " ")
    .replace(/\s+/g, " ")
    .trim();

describe("the clash mark", () => {
  it("writes its word on a filled background, in each kind", () => {
    const marks = (["clash", "tight", "same-cup", "no-coach"] as const).map((kind) => {
      const html = renderToStaticMarkup(h(kit.ClashMark, { kind }));
      return [words(html), /[ "]bg-[a-z]+[ "]/.test(html)];
    });
    expect(marks).toEqual([
      ["Clash", true],
      ["Tight", true],
      ["Same cup", true],
      ["No coach", true],
    ]);
  });
});

describe("the request mark", () => {
  it("outlines a pill with the state's word, unlike a clash mark", () => {
    const states = [
      "draft",
      "requested",
      "in-progress",
      "accepted",
      "declined",
      "to-review",
    ] as const;
    const marks = states.map((state) => {
      const html = renderToStaticMarkup(h(kit.RequestMark, { state }));
      const [pill] = /class="[^"]*"/.exec(html) ?? [""];
      return [words(html), /[ "]border[ -]/.test(pill), /[ "]rounded-box[ "]/.test(pill)];
    });
    expect(marks).toEqual(
      ["Draft", "Requested", "In progress", "Accepted", "Declined", "To review"].map((word) => [
        word,
        true,
        true,
      ]),
    );
  });

  it("says where an accepted time moves to", () => {
    const html = renderToStaticMarkup(
      h(kit.RequestMark, { state: "accepted", movesTo: "Sat 18:00" }),
    );
    expect(words(html)).toBe("Accepted moves to Sat 18:00");
  });

  it("has a look of its own in each state, with no fill such as a clash mark's", () => {
    const states = [
      "draft",
      "requested",
      "in-progress",
      "accepted",
      "declined",
      "to-review",
    ] as const;
    const looks = states.map((state) => {
      const html = renderToStaticMarkup(h(kit.RequestMark, { state }));
      const [pill] = /class="[^"]*"/.exec(html) ?? [""];
      // The look without the word: the outline and the icon
      return [pill, /<svg[^>]*class="lucide ([^ "]+)/.exec(html)?.[1]].join(" ");
    });
    expect([
      new Set(looks).size,
      looks.filter((look) => /[ "]bg-(danger|accent|secondary|primary|text|border)[ "]/.test(look)),
    ]).toEqual([states.length, []]);
  });
});

describe("a team's colour dot", () => {
  const dot = (colour: kit.TeamColour, on?: "dark") =>
    renderToStaticMarkup(h(kit.ColourDot, { colour, on }));

  it("is there in each of the 16 colours, each a colour of its own", () => {
    const fills = kit.teamColours.map((colour) => /bg-team-\d+/.exec(dot(colour))?.[0]);
    expect([kit.teamColours.length, new Set(fills).size]).toEqual([16, 16]);
  });

  it("takes the shade made for the dark surface there", () => {
    expect([dot(3).includes("on-dark"), dot(3, "dark").includes("bg-team-3-on-dark")]).toEqual([
      false,
      true,
    ]);
  });
});

describe("the detail pane", () => {
  const pane = (wide: boolean, open = true) =>
    renderToStaticMarkup(
      h(PaneLayout, {
        wide,
        open,
        title: "Game",
        onClose() {},
        detail: "Details",
        children: "All",
      }),
    );

  it("stands beside the content on a wide screen", () => {
    const html = pane(true);
    expect([html.includes("<dialog"), /<section[^>]*aria-labelledby/.test(html)]).toEqual([
      false,
      true,
    ]);
    expect(words(html)).toMatch(/^All Game Close Details$/);
  });

  it("is a sheet over the page on a narrow one", () => {
    const [box] = /<dialog[^>]*>/.exec(pane(false)) ?? [""];
    expect(box).toContain("mb-0");
  });

  it("shows only the content while nothing is open", () => {
    expect([words(pane(true, false)), words(pane(false, false))]).toEqual(["All", "All"]);
  });

  it("has what is given to stand aside in the side column until something is opened", () => {
    const with_ = (open: boolean) =>
      words(
        renderToStaticMarkup(
          h(PaneLayout, {
            wide: true,
            open,
            title: "Game",
            onClose() {},
            detail: "Details",
            aside: "Next",
            children: "All",
          }),
        ),
      );
    expect([with_(false), with_(true)]).toEqual(["All Next", "All Game Close Details"]);
  });

  it("closes by Escape and by a tap outside it, not by one inside", () => {
    const page = new EventTarget();
    const inside = new EventTarget();
    const element = { ownerDocument: page, contains: (node: unknown) => node === inside };
    let closed = 0;
    const stop = onDismiss(element as unknown as HTMLElement, () => closed++);
    const send = (type: string, target: EventTarget, key?: string) => {
      const event = new Event(type);
      Object.defineProperties(event, { target: { value: target }, key: { value: key } });
      page.dispatchEvent(event);
      return closed;
    };
    const outside = new EventTarget();
    expect([
      send("click", inside),
      send("click", outside),
      send("keydown", inside, "a"),
      send("keydown", inside, "Escape"),
    ]).toEqual([0, 1, 1, 2]);
    stop();
    expect(send("click", outside)).toBe(2);
  });
});

describe("the detail pane, exported", () => {
  it("is narrow where there is no window to measure", () => {
    const html = renderToStaticMarkup(
      h(kit.DetailPane, { open: true, title: "Game", onClose() {}, detail: "D", children: "All" }),
    );
    expect(html).toContain("<dialog");
  });
});

describe("the coach chips", () => {
  const options = ["Alex Berg", "Kim Lund", "Sam Holm"];
  const chips = renderToStaticMarkup(
    h(kit.CoachChips, { label: "Coaches", options, picked: ["Kim Lund"], onPick() {} }),
  );

  it("shows each pick as a chip that says it removes it, under a search field", () => {
    expect([
      chips.includes('aria-label="Remove Kim Lund"'),
      /<input[^>]*type="search"/.test(chips),
    ]).toEqual([true, true]);
  });

  it("finds by what is typed, ignoring case, among those not picked", () => {
    expect([suggested(options, ["Kim Lund"], "l"), suggested(options, [], "HOLM")]).toEqual([
      ["Alex Berg", "Sam Holm"],
      ["Sam Holm"],
    ]);
  });

  it("adds a pick to those there are, so that several can be picked", () => {
    let picked = ["Kim Lund"];
    const [first] = buttons(
      Suggestions({ found: ["Sam Holm"], onPick: (name) => (picked = [...picked, name]) }),
    );
    first!.props.onClick();
    expect(picked).toEqual(["Kim Lund", "Sam Holm"]);
  });

  it("removes the pick whose chip is tapped", () => {
    let removed = "";
    const [, second] = buttons(
      Chips({ picked: ["Alex Berg", "Kim Lund"], onRemove: (name) => (removed = name) }),
    );
    second!.props.onClick();
    expect(removed).toBe("Kim Lund");
  });
});

describe("the calendar grids and the list row", () => {
  const game = {
    id: 1,
    title: "P12",
    startsAt: "2027-08-16T18:00:00+02:00",
    endsAt: "2027-08-16T19:00:00+02:00",
    allDay: false,
    kind: "Match",
    tone: "neutral" as const,
    clash: "tight" as const,
    request: { state: "accepted" as const, movesTo: "Sat 18:00" },
    colour: 3 as const,
    onOpen() {},
  };
  const month = renderToStaticMarkup(
    h(kit.MonthGrid, { month: "2027-08", events: [game], onPickDay() {} }),
  );
  const day = renderToStaticMarkup(h(kit.TimeGrid, { days: ["2027-08-16"], events: [game] }));
  const row = renderToStaticMarkup(
    h(kit.Row, { lead: "18:00", title: "P12", clash: "tight", request: game.request, colour: 3 }),
  );

  it.each([
    ["month", month],
    ["day", day],
    ["row", row],
  ])("shows the clash mark, the request mark and the team colour: %s", (_, html) => {
    expect([
      />Tight</.test(html),
      /Accepted.*moves to.*Sat 18:00/.test(words(html)),
      html.includes("bg-team-3"),
      html.includes("border-solid border-secondary"),
    ]).toEqual([true, true, true, true]);
  });

  it("says the marks in the name of an event and of its day", () => {
    const named = 'aria-label="Open 18:00, P12, Match, Tight, Accepted moves to Sat 18:00';
    expect([month.includes(named), day.includes(named)]).toEqual([true, true]);
    expect(month).toContain(
      'aria-label="Monday 16 August, 1 event, Tight, Accepted moves to Sat 18:00"',
    );
  });

  it("leaves the marks of a cancelled event without the line through it", () => {
    const off = renderToStaticMarkup(
      h(kit.TimeGrid, { days: ["2027-08-16"], events: [{ ...game, struck: true }] }),
    );
    // A line goes on into everything but what is atomic on its line
    expect(off).toMatch(/<span class="block"><span class="inline-flex[^"]*">/);
  });

  it("gives the request mark less to write in a narrow column of a day", () => {
    const mark = renderToStaticMarkup(kit.RequestMark(game.request));
    // Narrow hours leave out the new time, and a narrower column the word too,
    // which a screen reader still has
    expect([
      mark.includes("@max-[12rem]/hours:sr-only"),
      mark.includes("@max-[8rem]/hours:sr-only"),
      mark.includes("@max-[8rem]/cell:sr-only"),
      day.includes("@container/hours"),
      month.includes("@container/cell"),
    ]).toEqual([true, true, true, true, true]);
  });

  it("has its words as its name and its tooltip, for where only its icon is seen", () => {
    const mark = renderToStaticMarkup(kit.RequestMark(game.request));
    const [pill] = /<span[^>]*>/.exec(mark) ?? [""];
    expect([
      pill.includes('role="img"'),
      pill.includes('aria-label="Accepted moves to Sat 18:00"'),
      pill.includes('title="Accepted moves to Sat 18:00"'),
    ]).toEqual([true, true, true]);
  });

  it("draws a marked event as at least an hour and a half, with one mark too", () => {
    const height = (event: kit.GridEvent) =>
      /top:[^;]+;height:([^;"]+)/.exec(
        renderToStaticMarkup(h(kit.TimeGrid, { days: ["2027-08-16"], events: [event] })),
      )?.[1];
    const short = {
      ...game,
      startsAt: "2027-08-16T10:00:00+02:00",
      endsAt: "2027-08-16T10:30:00+02:00",
    };
    const long = {
      ...short,
      clash: undefined,
      request: undefined,
      endsAt: "2027-08-16T11:30:00+02:00",
    };
    // An hour and a half of the twelve hours of a day
    expect(height(long)).toBe("12.5%");
    expect([
      height({ ...short, request: undefined }),
      height({ ...short, clash: undefined }),
    ]).toEqual([height(long), height(long)]);
  });

  it("marks a day without room for words by a sign for each kind of mark", () => {
    const signs = month.split('@2xl:hidden">').slice(1).join("");
    expect([
      signs.includes("lucide-triangle-alert"),
      signs.includes("lucide-message-square"),
    ]).toEqual([true, true]);
  });

  it("says the marks of events folded into one button, the worst first", () => {
    const other = { ...game, id: 2, clash: "clash" as const, request: undefined };
    const third = { ...game, id: 3, clash: undefined, request: undefined };
    const week = renderToStaticMarkup(
      h(kit.TimeGrid, {
        days: ["2027-08-16", "2027-08-17"],
        events: [game, other, third],
        onPickDay() {},
      }),
    );
    expect(week).toContain(
      'aria-label="3 events at 18:00, Monday 16 August: show the day, Clash, Tight, Accepted moves to Sat 18:00"',
    );
  });
});
