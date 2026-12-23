// How an LLM reaches the club's skali over MCP: whether it may, what it is told
// and the address to give it.

import type { McpSettings, McpSettingsChange } from "@skali/client";
import {
  Button,
  CopyField,
  FormField,
  Message,
  PageLayout,
  Panel,
  SectionTitle,
  Switch,
  TextArea,
  TextInput,
} from "@skali/kit";
import { useEffect, useState, type FormEvent } from "react";
import { client } from "./client";

/** What the two text fields hold. */
interface Text {
  name: string;
  instructions: string;
}

/** The fields as stored; the instructions box starts with the template. */
export function shownText(settings: McpSettings): Text {
  return {
    name: settings.server_name ?? "",
    instructions: settings.instructions ?? settings.default_instructions,
  };
}

interface McpSettingsViewProps {
  settings: McpSettings;
  text: Text;
  waiting: boolean;
  onSwitch: (change: McpSettingsChange) => void;
  onText: (text: Partial<Text>) => void;
  onSave: (event: FormEvent<HTMLFormElement>) => void;
}

/** The switches are saved as they are flipped, the texts with their button. */
export function McpSettingsView(props: McpSettingsViewProps) {
  const { settings, text, waiting, onSwitch, onText, onSave } = props;
  return (
    <>
      <Panel>
        <SectionTitle>Connection</SectionTitle>
        <Switch
          label="Turn MCP on"
          checked={settings.enabled}
          disabled={waiting}
          onChange={(event) => onSwitch({ enabled: event.target.checked })}
        />
        <div className="flex flex-col gap-1">
          <Switch
            label="Allow anonymous access"
            checked={settings.anonymous}
            disabled={waiting}
            onChange={(event) => onSwitch({ anonymous: event.target.checked })}
          />
          <p className="text-sm text-muted">
            This is the only way to connect until login over MCP exists. Anyone with the address can
            then use what is granted to the public.
          </p>
        </div>
        <CopyField
          label="Address"
          value={settings.address}
          note="Paste it into your LLM client where it asks for an MCP server."
        />
      </Panel>
      <Panel>
        <SectionTitle>What a client is told</SectionTitle>
        <form onSubmit={onSave} className="flex flex-col items-stretch gap-5">
          <FormField label="Server name" hint="Left empty, it is the panel's name.">
            <TextInput
              value={text.name}
              placeholder={settings.default_name}
              onChange={(event) => onText({ name: event.target.value })}
            />
          </FormField>
          <FormField
            label="Instructions"
            hint="How an LLM is to use what it finds here. Left empty, the text skali starts with is used."
          >
            <TextArea
              rows={6}
              value={text.instructions}
              onChange={(event) => onText({ instructions: event.target.value })}
            />
          </FormField>
          <div>
            <Button type="submit" disabled={waiting}>
              Save
            </Button>
          </div>
        </form>
      </Panel>
    </>
  );
}

export function McpPage() {
  // Null until it is loaded
  const [settings, setSettings] = useState<McpSettings | null>(null);
  const [text, setText] = useState<Text | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const [saved, setSaved] = useState(false);
  const [waiting, setWaiting] = useState(false);

  async function load() {
    const now = await client.mcpSettings();
    setSettings(now);
    return now;
  }

  useEffect(() => {
    load()
      .then((now) => setText(shownText(now)))
      .catch(() => setMessage("Could not load the MCP settings. Reload the page."));
  }, []);

  /** A switch leaves what is being written as it is. */
  async function send(change: McpSettingsChange) {
    setMessage(null);
    setSaved(false);
    setWaiting(true);
    try {
      await client.updateMcpSettings(change);
      const now = await load();
      if (change.instructions !== undefined) {
        setText(shownText(now));
      }
      setSaved(true);
    } catch {
      setMessage("Could not save the MCP settings. Try again.");
    } finally {
      setWaiting(false);
    }
  }

  function save(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const { name, instructions } = text!;
    // The template stays unstored, so that it follows the server name
    const own = instructions.trim() === settings!.default_instructions ? "" : instructions;
    void send({ server_name: name, instructions: own });
  }

  return (
    <PageLayout title="MCP">
      <div className="flex max-w-3xl flex-col gap-8">
        {settings && text && (
          <McpSettingsView
            settings={settings}
            text={text}
            waiting={waiting}
            onSwitch={(change) => void send(change)}
            onText={(change) => {
              setText({ ...text, ...change });
              setSaved(false);
            }}
            onSave={save}
          />
        )}
        {message && <Message>{message}</Message>}
        {/* Always there, so that screen readers notice when it gets its text */}
        <p role="status">{saved && "Saved."}</p>
      </div>
    </PageLayout>
  );
}
