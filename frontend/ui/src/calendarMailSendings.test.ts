import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { MailSendings, type Sending } from "../../../tiles/calendar/frontend/src/post/MailSendings";

/** The texts of the one row of a sending, in the order they are read. */
function row(result: Sending["result"], reason: string | null): string[] {
  const sendings = [{ saturday: "2098-08-16", result, reason }];
  const list = renderToStaticMarkup(h(MailSendings, { sendings }));
  const [rows = ""] = list.split("</ul>");
  return [...rows.matchAll(/>([^<]+)</g)].map(([, text = ""]) => text);
}

it("names the state of a partly failed sending once, beside why", () => {
  const texts = row("partly_failed", "the mail server refused the mail (550)");

  expect(texts).toEqual(["16", "Aug", "The mail server refused the mail (550)", "Partly sent"]);
});

it("says that an interrupted sending may not have reached everyone", () => {
  expect(row("interrupted", null)).toEqual([
    "16",
    "Aug",
    "The mail may not have reached everyone",
    "Interrupted",
    "It is not sent again.",
  ]);
});
