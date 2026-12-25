import { ApiError } from "@skali/client";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { fields, refusal, SourceForm, values } from "../../../tiles/teams/frontend/src/SourceForm";

const defaults = {
  address: "",
  coach_headings: ["Tränare", "Coacher"],
  other_headings: ["Kontaktperson", "Information"],
  pause_ms: 1500,
};

it("starts from the default headings and pause, with an empty address", () => {
  const form = renderToStaticMarkup(
    h(SourceForm, { source: defaults, save: async () => defaults, crawledTeams: async () => 0 }),
  );
  const inputs = [...form.matchAll(/<input[^>]* value="([^"]*)"/g)].map((input) => input[1]);
  const areas = [...form.matchAll(/<textarea[^>]*>([^<]*)</g)].map((area) => area[1]);
  expect([inputs, areas]).toEqual([
    ["", "1.5"],
    ["Tränare\nCoacher", "Kontaktperson\nInformation"],
  ]);
});

it("asks for the pause in seconds", () => {
  const form = renderToStaticMarkup(
    h(SourceForm, { source: defaults, save: async () => defaults, crawledTeams: async () => 0 }),
  );
  expect(form).toContain("Pause between requests, in seconds");
});

it("saves a pause given in seconds as milliseconds, and shows it again in seconds", () => {
  const saved = values({ ...fields(defaults), pause: "2.5" });
  expect([saved.pause_ms, fields(saved).pause]).toEqual([2500, "2.5"]);
});

it("says each reason for a refusal in words of its own", () => {
  const unknown = refusal(new ApiError(500, null));
  const said = ["address_invalid", "coach_headings_empty", "heading_in_both"].map((reason) =>
    refusal(new ApiError(400, reason)),
  );
  expect(new Set([...said, unknown]).size).toBe(4);
});
