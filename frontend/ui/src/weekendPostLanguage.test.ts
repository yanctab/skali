import { createClient } from "@skali/client";
import { setLanguage } from "@skali/kit/language";
import { createElement as h, type ReactElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { Background, upload } from "../../../tiles/calendar/frontend/src/post/Background";
import { LookFields, refusalText, type Look } from "../../../tiles/calendar/frontend/src/post/Look";
import { MailRecipients } from "../../../tiles/calendar/frontend/src/post/MailRecipients";
import { MailSchedule } from "../../../tiles/calendar/frontend/src/post/MailSchedule";
import { MailSendings, type Sending } from "../../../tiles/calendar/frontend/src/post/MailSendings";
import { MailSendNow } from "../../../tiles/calendar/frontend/src/post/MailSendNow";
import { MailSendToAll, questions } from "../../../tiles/calendar/frontend/src/post/MailSendToAll";
import type { MailPreview } from "../../../tiles/calendar/frontend/src/post/MailStep";
import { HeldNote } from "../../../tiles/calendar/frontend/src/post/HeldNote";
import { LookSection } from "../../../tiles/calendar/frontend/src/post/LookSection";
import {
  drawPreview,
  Preview,
  PreviewView,
} from "../../../tiles/calendar/frontend/src/post/Preview";
import { Picture } from "../../../tiles/calendar/frontend/src/post/Picture";
import { PostMailTab } from "../../../tiles/calendar/frontend/src/post/PostMailTab";
import { PostRows, type Post } from "../../../tiles/calendar/frontend/src/post/PostRows";
import { PostText } from "../../../tiles/calendar/frontend/src/post/PostText";
import { Sample, SampleView } from "../../../tiles/calendar/frontend/src/post/Sample";
import { Templates, TemplatesView } from "../../../tiles/calendar/frontend/src/post/Templates";
import { VenuesView } from "../../../tiles/calendar/frontend/src/post/Venues";
import {
  pageLead,
  PictureStep,
  WeekendPostPage,
} from "../../../tiles/calendar/frontend/src/post/WeekendPostPage";

/** What people have written, and names, which no language changes. */
const looked = ["F, D", "first", "second", "third", "fourth"];
/** What the mail tab and the sends show as written: the last two are from the server. */
const mailed = ["ann@club.example", "Our subject", "Ann Admin", "Mailbox full"];
const written = [
  ...looked,
  ...mailed,
  "North Hall",
  "Our own line",
  "{days}",
  "{day}",
  "Guests",
  "F12",
];

/** Names, and words that Swedish writes as English does. */
const same = [
  "Inter",
  "Montserrat",
  "Oswald",
  "Roboto Condensed",
  "Bebas Neue",
  "Titillium Web",
  "Text",
];

/** Whether something is left of a text without the names and the words that are the same. */
const translatable = (text: string) =>
  /\p{L}/u.test([...written, ...same].reduce((rest, word) => rest.replaceAll(word, ""), text));

/** What a person reads or hears in the markup: its texts and the texts in its attributes. */
const words = (markup: string) =>
  [...markup.matchAll(/>([^<]+)<| (?:alt|aria-label|placeholder|title)="([^"]+)"/g)]
    .map((found) => (found[1] ?? found[2])!.trim())
    .filter((text) => /\p{L}/u.test(text));

/** What is said in Swedish as it was in English. */
async function english(shown: () => string[] | Promise<string[]>): Promise<string[]> {
  const said = async (language: string) => {
    setLanguage(language);
    return shown();
  };
  try {
    const inEnglish = await said("en");
    return (await said("sv")).filter((text) => inEnglish.includes(text) && translatable(text));
  } finally {
    setLanguage("en");
  }
}

const rendered = (...views: ReactElement[]) =>
  views.flatMap((view) => words(renderToStaticMarkup(view)));

const nothing = () => {};
const client = { readModule: () => new Promise<never>(() => {}), me: async () => null } as never;
const tile = { client, moduleId: "calendar" };

const look: Look = {
  area_left: 10,
  area_top: 15,
  area_width: 45,
  area_height: 70,
  font: "Oswald",
  colour1: "first",
  colour2: "second",
  text_colour: "third",
  team_prefixes: "F, D",
  panel_colour: "fourth",
  panel_opacity: 60,
  opponent_weight: "regular",
  row_spacing: 150,
  heading_size: 140,
  date_weight: "semibold",
  auto_adjust: false,
};

/** Every reason the server gives for refusing a look. */
const lookReasons = [
  "invalid_colour_colour1",
  "area_out_of_bounds",
  "font_unknown",
  "panel_opacity_out_of_range",
  "opponent_weight_unknown",
  "row_spacing_out_of_range",
  "heading_size_out_of_range",
  "date_weight_unknown",
];

/** A start of a PNG that is not square, in base64. */
const oblong = btoa(`\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR\0\0\0\x02\0\0\0\x03`);

/** What the preview says of each way the server answers. */
async function previews() {
  const reasons = [
    null,
    "no_background",
    "too_many_games_for_area",
    "row_too_wide_for_area",
    "render_failed",
  ];
  const drawn = await Promise.all(
    reasons.map((reason) => {
      const answering = createClient(async () =>
        Response.json({ png_base64: reason ? null : oblong, picture_refused: reason }),
      );
      return drawPreview(answering, "calendar", look);
    }),
  );
  return rendered(
    ...drawn.map((picture) => h(PreviewView, { look, ...picture })),
    h(PreviewView, { look: { ...look, auto_adjust: true }, ...drawn[0]! }),
  );
}

/** Why a chosen file is not uploaded. */
async function refusedUploads() {
  const refusing = createClient(async () => Response.json({ reason: "x" }, { status: 500 }));
  const files = [
    new Blob(["x"], { type: "image/svg+xml" }),
    new Blob([new Uint8Array(5 * 1024 * 1024 + 1)], { type: "image/png" }),
    new Blob(["x"], { type: "image/png" }),
  ];
  const said = await Promise.all(files.map((file) => upload(refusing, "calendar", file)));
  return said.map(String);
}

const pictureTab = async () => [
  ...rendered(
    h(Background, tile),
    h(LookSection, { ...tile, background: 0 }),
    h(Preview, { ...tile, look, background: 0 }),
    ...[true, false].map((auto_adjust) =>
      h(LookFields, { look: { ...look, auto_adjust }, refused: null, onChange: nothing }),
    ),
    h(LookFields, {
      look: { ...look, auto_adjust: true },
      refused: "area_out_of_bounds",
      onChange: nothing,
    }),
  ),
  ...lookReasons.map((reason) => String(refusalText(reason))),
  ...(await previews()),
  ...(await refusedUploads()),
];

describe("the weekend post's picture in the chosen language", () => {
  it("leaves no English text in Swedish on the Picture tab", async () => {
    expect(await english(pictureTab)).toEqual([]);
  });

  it("shows what has been written as written", async () => {
    setLanguage("sv");
    const fields = renderToStaticMarkup(h(LookFields, { look, refused: null, onChange: nothing }));
    setLanguage("en");

    expect(looked.filter((value) => !fields.includes(`value="${value}"`))).toEqual([]);
  });
});

const templates = { post_template: "{days}", line_template: "Our own line", day_template: "{day}" };

const venues = (coming: { venue: string; count: number }[]) =>
  h(VenuesView, {
    text: "North Hall",
    coming,
    saving: false,
    said: null,
    failed: false,
    onText: nothing,
    onSave: nothing,
  });

const templatesView = (refused: string | null) =>
  h(TemplatesView, {
    templates,
    saving: false,
    said: null,
    refused,
    failed: false,
    onChange: nothing,
    onSave: nothing,
  });

const textTab = () =>
  rendered(
    h(Templates, tile),
    ...["post_placeholder_unknown", "line_placeholder_unknown", "day_placeholder_unknown"].map(
      (reason) => templatesView(reason),
    ),
    venues([
      { venue: "North Hall", count: 1 },
      { venue: "North Hall 2", count: 3 },
    ]),
    venues([]),
  );

describe("the weekend post's text in the chosen language", () => {
  it("leaves no English text in Swedish on the Text and venues tab", async () => {
    expect(await english(textTab)).toEqual([]);
  });

  it("shows the templates and venues as written", () => {
    setLanguage("sv");
    const markup = [templatesView(null), venues([{ venue: "North Hall", count: 1 }])]
      .map((view) => renderToStaticMarkup(view))
      .join("");
    setLanguage("en");

    expect(["Our own line", "North Hall", "{days}"].filter((is) => !markup.includes(is))).toEqual(
      [],
    );
  });

  it("counts the games at a venue by the plural of Swedish", () => {
    setLanguage("sv");
    const said = (count: number) =>
      renderToStaticMarkup(venues([{ venue: "North Hall", count }])).replace(/\d+/g, "");
    try {
      expect(said(1)).not.toEqual(said(2));
    } finally {
      setLanguage("en");
    }
  });
});

const post: Post = {
  days: [
    {
      date: "2098-09-06",
      rows: [
        {
          id: "7",
          starts_at: "2098-09-06T10:00:00+02:00",
          venue: "North Hall",
          host: null,
          opponent: "Guests",
          chips: ["F12"],
        },
      ],
    },
  ],
  left_out: { cancelled: 1, all_day: 2 },
  venues_set: true,
};

const step = (read: Post | null, unticked: string[] = []) =>
  h(PictureStep, {
    moduleId: "calendar",
    post: read,
    unticked: new Set<string>(unticked),
    unwritten: true,
    picture: { png: "abc", reason: null },
    text: "Our own line",
    onText: nothing,
  });

const rows = (read: Post) =>
  h(PostRows, { post: read, unticked: new Set<string>(), onTick: nothing, onName: nothing });

const weekendPage = () => [
  ...rendered(
    h(WeekendPostPage, { ...tile, tileId: "weekend-post" } as never),
    rows(post),
    rows({ ...post, days: [] }),
    rows({ ...post, venues_set: false }),
    step(null),
    step(post, ["7"]),
    step({ ...post, days: [] }),
    step({ ...post, venues_set: false }),
    h(Picture, { png: null, reason: "no_background" }),
    h(Picture, { png: null, reason: "row_too_wide_for_area", game: "F12", side: "home" }),
    h(PostText, { text: "Our own line", onText: nothing }),
    h(Sample, { moduleId: "calendar" }),
    h(SampleView, { moduleId: "calendar", missing: true, onMissing: nothing }),
    h(HeldNote, {
      held: { saturday: "2098-09-06", reason: "no_background", game: null, side: null },
    }),
  ),
  pageLead(true),
  pageLead(false),
];

describe("the Weekend post page in the chosen language", () => {
  it("leaves no English text in Swedish", async () => {
    expect(await english(weekendPage)).toEqual([]);
  });
});

const recipients = (list: "recipients" | "held", addresses: string[]) =>
  h(MailRecipients, {
    list,
    recipients: addresses.map((address, id) => ({ id, address })),
    add: async () => {},
    remove: async () => {},
  });

const schedule = h(MailSchedule, {
  stored: { enabled: true, weekday: 5, subject_template: "Our subject" },
  save: async () => {},
});

const mailTab = () =>
  rendered(
    h(PostMailTab, tile),
    schedule,
    ...(["recipients", "held"] as const).flatMap((list) => [
      recipients(list, []),
      recipients(list, ["ann@club.example"]),
    ]),
  );

const mail = (count: number): MailPreview => ({
  saturday: "2098-08-16",
  sunday: "2098-08-17",
  from: null,
  recipients: { count, addresses: [] },
  subject: "Our subject",
  text: "Our own line",
  png_base64: null,
  picture_refused: null,
  no_picture_line: null,
  checks: [
    {
      code: "sent_already",
      blocks: false,
      sent_at: "2098-08-10T12:00:00Z",
      by: "Ann Admin",
      reached: count,
    },
  ],
});

const sendToAll = (count: number) =>
  h(MailSendToAll, {
    preview: mail(count),
    games: 1,
    disabled: false,
    send: async () => ({ result: "sent", reason: null }),
    sent: nothing,
  });

const results: Sending["result"][] = [
  "sent",
  "partly_failed",
  "failed",
  "no_games",
  "no_recipients",
  "held",
  "interrupted",
];

const sendings = h(MailSendings, {
  sendings: [
    ...results.map((result, at) => ({
      saturday: `2098-08-0${at + 1}`,
      result,
      reason: null,
      by: "Ann Admin",
    })),
    { saturday: "2098-08-09", result: "failed", reason: "Mailbox full" },
  ],
});

const sends = () => [
  ...rendered(
    h(MailSendNow, {
      disabled: false,
      send: async () => ({ result: "sent", reason: null }),
      sent: nothing,
    }),
    sendToAll(2),
    sendings,
    h(MailSendings, { sendings: [] }),
  ),
  ...questions(mail(2), 2).flatMap(({ lines, confirm }) => [...lines, confirm]),
];

describe("the weekend post's mail in the chosen language", () => {
  it("leaves no English text in Swedish on the Recipients and weekly mail tab", async () => {
    expect(await english(mailTab)).toEqual([]);
  });

  it("leaves no English text in Swedish in the sends and the last sendings", async () => {
    expect(await english(sends)).toEqual([]);
  });

  it("shows addresses, the subject, names and the server's reason as written", () => {
    setLanguage("sv");
    const markup = [schedule, recipients("recipients", ["ann@club.example"]), sendings]
      .map((view) => renderToStaticMarkup(view))
      .join("");
    setLanguage("en");

    expect(mailed.filter((value) => !markup.includes(value))).toEqual([]);
  });

  it("counts the recipients by each language's own plural", () => {
    const reads = (language: string) => {
      setLanguage(language);
      const [one, two] = [1, 2].map((count) =>
        renderToStaticMarkup(sendToAll(count)).replace(/\d+/g, ""),
      );
      return one === two ? "alike" : "apart";
    };
    try {
      // Swedish has one word for one and for many, English two
      expect([reads("en"), reads("sv")]).toEqual(["apart", "alike"]);
    } finally {
      setLanguage("en");
    }
  });
});
