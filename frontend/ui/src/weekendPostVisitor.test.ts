import { createClient } from "@skali/client";
import { expect, it } from "vitest";
import { readLately } from "../../../tiles/calendar/frontend/src/post/MailSendings";

it("does not end a visitor's session by reading what only a sender may", async () => {
  let ended = false;
  // The record of the weekly mail is for logged-in users only
  const client = createClient(
    async () => Response.json({ reason: "login_required" }, { status: 401 }),
    () => {
      ended = true;
    },
  );

  await readLately(client, "calendar", false)?.catch(() => {});

  expect(ended).toBe(false);
});
