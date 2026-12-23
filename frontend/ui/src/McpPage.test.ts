import type { McpSettings } from "@skali/client";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { McpSettingsView, shownText } from "./McpPage";

const settings: McpSettings = {
  enabled: true,
  anonymous: false,
  server_name: null,
  instructions: null,
  default_name: "Example Club",
  default_instructions: "This is the skali of Example Club.",
  address: "https://club.example/mcp",
};

const nothing = () => undefined;

describe("the MCP page", () => {
  it("has the two switches, the name, the instructions and the address to copy", () => {
    const markup = renderToStaticMarkup(
      createElement(McpSettingsView, {
        settings,
        text: shownText(settings),
        waiting: false,
        onSwitch: nothing,
        onText: nothing,
        onSave: nothing,
      }),
    );
    for (const part of [
      /role="switch"[^>]*checked=""/,
      /Turn MCP on/,
      /Allow anonymous access/,
      /only way to connect until login over MCP exists/,
      /placeholder="Example Club"/,
      /<textarea[^>]*>This is the skali of Example Club\.<\/textarea>/,
      /<input readOnly=""[^>]*value="https:\/\/club\.example\/mcp"/,
      />Copy<\/span><\/button>/,
    ]) {
      expect(markup).toMatch(part);
    }
  });
});
