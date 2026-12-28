import { createClient } from "@skali/client";
import { expect, it } from "vitest";
import { saveSchedule } from "../../../tiles/calendar/frontend/src/post/MailSchedule";
import { saveTemplates } from "../../../tiles/calendar/frontend/src/post/Templates";

// What the server answers when nothing is stored: the defaults of the language
// in force, which a save must not store
const schedule = { enabled: false, weekday: 7, subject_template: "Home games, {datum}" };
const templates = { post_template: "{days}", line_template: "{time}", day_template: "{day}" };

it("the mail form sends only the fields the admin changed", async () => {
  const sent: unknown[] = [];
  const save = async (change: unknown) => void sent.push(change);

  await saveSchedule(save, schedule, { ...schedule, weekday: 5 });
  await saveSchedule(save, schedule, { ...schedule, enabled: true, subject_template: "Games" });
  await saveSchedule(save, schedule, schedule);

  expect(sent).toEqual([{ weekday: 5 }, { enabled: true, subject_template: "Games" }, {}]);
});

it("the templates form sends only the templates the admin changed", async () => {
  const sent: string[] = [];
  const client = createClient(
    async (_path, init) => {
      sent.push(String(init?.body));
      return Response.json({});
    },
    () => {},
    () => {},
  );

  await saveTemplates(client, "calendar", templates, { ...templates, line_template: "{home}" });
  await saveTemplates(client, "calendar", templates, templates);

  expect(sent).toEqual([JSON.stringify({ line_template: "{home}" }), "{}"]);
});
