import { createClient } from "@skali/client";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { question } from "../../../tiles/calendar/frontend/src/post/MailSendToAll";
import { PostMailTab } from "../../../tiles/calendar/frontend/src/post/PostMailTab";

const coming = {
  saturday: "2098-08-16",
  sunday: "2098-08-17",
  recipients: 3,
  home_games: true,
  sent_at: null,
  under_way: false,
};

it("has a button that sends the post to everyone", () => {
  const client = createClient(
    async () => Response.json({}),
    () => {},
    () => {},
  );
  const tab = renderToStaticMarkup(h(PostMailTab, { client, moduleId: "calendar" }));

  expect(tab).toMatch(/<button[^>]*>(<span>)?Send now to everyone</);
});

it("sets Send now to everyone apart from Send now to me, as the danger button", () => {
  const client = createClient(
    async () => Response.json({}),
    () => {},
    () => {},
  );
  const tab = renderToStaticMarkup(h(PostMailTab, { client, moduleId: "calendar" }));
  const look = (label: string) =>
    new RegExp(`<button[^>]*class="([^"]*)"[^>]*>(?:<span>)?${label}<`).exec(tab)?.[1];

  expect(look("Send now to everyone")).toContain("bg-danger");
  expect(look("Send now to me")).not.toContain("bg-danger");
});

it("puts Send now to everyone in a panel of its own after the recipients, not by Send now to me", () => {
  const client = createClient(
    async () => Response.json({}),
    () => {},
    () => {},
  );
  const tab = renderToStaticMarkup(h(PostMailTab, { client, moduleId: "calendar" }));
  const at = (text: string) => tab.indexOf(text);

  expect(at("Send now to me")).toBeGreaterThan(-1);
  expect(at("Send now to me")).toBeLessThan(at(">Recipients<"));
  expect(at(">Recipients<")).toBeLessThan(at(">Send to everyone now<"));
  expect(at(">Send to everyone now<")).toBeLessThan(at("Send now to everyone<"));
});

it("asks with the weekend and how many get it", () => {
  expect(question(coming)).toEqual({
    text: "Send the post for 16–17 August to 3 recipients? The weekly mail will not send it again.",
    confirm: "Send to everyone",
  });
});

it("names both months of a weekend across two, and one recipient as one", () => {
  const across = { ...coming, saturday: "2098-05-31", sunday: "2098-06-01", recipients: 1 };

  expect(question(across).text).toContain("31 May–1 June to 1 recipient?");
});

it("says when the post went out before it is sent again", () => {
  const asked = question({ ...coming, sent_at: "2098-08-10T12:00:00Z" });

  expect([asked.text, asked.confirm]).toEqual([
    expect.stringMatching(/was already sent on .*10 Aug.* Send it again to 3 recipients\?/),
    "Send again",
  ]);
});

it("offers to send nothing when there is nothing to send, or it is being sent", () => {
  const cases = [
    { ...coming, home_games: false },
    { ...coming, recipients: 0 },
    { ...coming, under_way: true },
  ].map(question);

  expect(cases).toEqual([
    {
      text: "There are no home games on 16–17 August, so there is nothing to send.",
      confirm: null,
    },
    {
      text: "There are no recipients for the post of 16–17 August, so there is nothing to send.",
      confirm: null,
    },
    { text: "The post for 16–17 August is being sent right now.", confirm: null },
  ]);
});
