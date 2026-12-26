import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { MailSendings } from "../../../tiles/calendar/frontend/src/post/MailSendings";

it("says that an interrupted sending may not have reached everyone", () => {
  const sendings = [{ saturday: "2098-08-16", result: "interrupted" as const, reason: null }];
  const list = renderToStaticMarkup(h(MailSendings, { sendings }));

  expect(list).toMatch(/>Interrupted<.*The mail may not have reached everyone/);
});
