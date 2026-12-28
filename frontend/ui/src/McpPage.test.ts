import { ApiError, type McpSettings, type McpSettingsChange } from "@skali/client";
import { setLanguage } from "@skali/kit/language";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { McpPage, McpSettingsView, saveLimit, shownText } from "./McpPage";
import { mcpTexts } from "./texts/mcp";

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

const view = (limitRefusal: string | null = null, stored = settings) =>
  renderToStaticMarkup(
    createElement(McpSettingsView, {
      settings: stored,
      text: shownText(stored),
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

  it("is written from its text files in the chosen language, names and instructions as written", async () => {
    setLanguage("sv");
    try {
      const refuse = () => Promise.reject(new ApiError(400, "invalid_requests_per_minute"));
      const refusal = await saveLimit(refuse, "5");
      const own = view(null, { ...settings, instructions: "Answer in a friendly way." });
      // As a reader sees them: the markup writes an apostrophe as an entity
      const html = (renderToStaticMarkup(createElement(McpPage)) + view(refusal)).replaceAll(
        "&#x27;",
        "'",
      );
      // Loading, saving and failing to save come only after an answer from the server
      const shown = [
        mcpTexts.title,
        mcpTexts.lead,
        mcpTexts.connection,
        mcpTexts.turnOn,
        mcpTexts.anonymous,
        mcpTexts.anonymousHint,
        mcpTexts.limit,
        mcpTexts.limitHint,
        mcpTexts.badLimit,
        mcpTexts.saveLimit,
        mcpTexts.address,
        mcpTexts.addressNote,
        mcpTexts.told,
        mcpTexts.serverName,
        mcpTexts.serverNameHint,
        mcpTexts.instructions,
        mcpTexts.instructionsHint,
        mcpTexts.save,
      ];
      expect(shown.filter((text) => !html.includes(text))).toEqual([]);
      expect(html).toContain('placeholder="Example Club"');
      expect(html).toContain(">This is the skali of Example Club.</textarea>");
      expect(own).toContain(">Answer in a friendly way.</textarea>");
    } finally {
      setLanguage("en");
    }
  });
});
