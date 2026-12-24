import { ApiError, type McpSettings, type McpSettingsChange } from "@skali/client";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { McpSettingsView, saveLimit, shownText } from "./McpPage";

const settings: McpSettings = {
  enabled: true,
  anonymous: false,
  server_name: null,
  instructions: null,
  requests_per_minute: 60,
  default_name: "Example Club",
  default_instructions: "This is the skali of Example Club.",
  address: "https://club.example/mcp",
};

const nothing = () => undefined;

const view = (limitRefusal: string | null = null) =>
  renderToStaticMarkup(
    createElement(McpSettingsView, {
      settings,
      text: shownText(settings),
      limitRefusal,
      waiting: false,
      onSwitch: nothing,
      onText: nothing,
      onSave: nothing,
      onSaveLimit: nothing,
    }),
  );

describe("the MCP page", () => {
  it("has the two switches, the name, the instructions and the address to copy", () => {
    const markup = view();
    for (const part of [
      /role="switch"[^>]*checked=""/,
      /Turn MCP on/,
      /Allow anonymous access/,
      /only way to connect until login over MCP exists/,
      /placeholder="Example Club"/,
      /<textarea[^>]*>This is the skali of Example Club\.<\/textarea>/,
      /<input readOnly=""[^>]*value="https:\/\/club\.example\/mcp"/,
      />Copy<\/span><span[^>]*invisible[^>]*>Copied<\/span><\/span><\/span><\/button>/,
    ]) {
      expect(markup).toMatch(part);
    }
  });

  it("has the field for the requests per minute, with what is stored", () => {
    expect(view()).toMatch(
      /Requests per minute per address<\/span><input[^>]*type="number"[^>]*value="60"/,
    );
  });

  it("saves the requests per minute as a number", async () => {
    const sent: McpSettingsChange[] = [];
    const refusal = await saveLimit(async (change) => void sent.push(change), "120");
    expect([sent, refusal]).toEqual([[{ requests_per_minute: 120 }], null]);
  });

  it("shows the refusal of a value out of range at the field", async () => {
    const refuse = () => Promise.reject(new ApiError(400, "invalid_requests_per_minute"));
    const refusal = await saveLimit(refuse, "5");
    expect(view(refusal)).toMatch(
      /aria-invalid="true"[\s\S]*Choose a whole number from 10 to 600\./,
    );
  });
});
