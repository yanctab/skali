// How an LLM reaches the club's skali over MCP: whether it may and how often,
// what it is told and the address to give it.

import { ApiError, type McpSettings, type McpSettingsChange } from "@skali/client";
import {
  Button,
  CopyField,
  FormField,
  Hint,
  Message,
  PageLayout,
  Panel,
  SectionTitle,
  Switch,
  TextArea,
  TextInput,
} from "@skali/kit";
import { MessageSquare, Plug } from "lucide-react";
import { useEffect, useState, type FormEvent } from "react";
import { client } from "./client";

/** What the fields that are typed in hold. */
interface Text {
  name: string;
  instructions: string;
  limit: string;
}

/** The fields as stored; the instructions box starts with the template. */
export function shownText(settings: McpSettings): Text {
  return {
    name: settings.server_name ?? "",
    instructions: settings.instructions ?? settings.default_instructions,
    limit: String(settings.requests_per_minute),
  };
}

/** Saves the limit as written; answers why it was refused, or null. */
export async function saveLimit(
  update: (change: McpSettingsChange) => Promise<void>,
  written: string,
): Promise<string | null> {
  try {
    await update({ requests_per_minute: Number(written) });
    return null;
  } catch (error) {
    // 422 is a number that is not whole
    if (error instanceof ApiError && (error.status === 400 || error.status === 422)) {
      return "Choose a whole number from 10 to 600.";
    }
    throw error;
  }
}

interface McpSettingsViewProps {
  settings: McpSettings;
  text: Text;
  limitRefusal: string | null;
  waiting: boolean;
  onSwitch: (change: McpSettingsChange) => void;
  onText: (text: Partial<Text>) => void;
  onSave: (event: FormEvent<HTMLFormElement>) => void;
  onSaveLimit: (event: FormEvent<HTMLFormElement>) => void;
}

/** The switches are saved as they are flipped, what is typed with its button. */
export function McpSettingsView(props: McpSettingsViewProps) {
  const { settings, text, limitRefusal, waiting, onSwitch, onText, onSave, onSaveLimit } = props;
  return (
    <>
      <Panel>
        <SectionTitle icon={<Plug size={20} />}>Connection</SectionTitle>
        <Switch
          label="Turn MCP on"
          checked={settings.enabled}
          aria-disabled={waiting}
          onChange={(event) => onSwitch({ enabled: event.target.checked })}
        />
        <div className="flex flex-col gap-1">
          <Switch
            label="Allow anonymous access"
            checked={settings.anonymous}
            aria-disabled={waiting}
            onChange={(event) => onSwitch({ anonymous: event.target.checked })}
          />
          <Hint>
            This is the only way to connect until login over MCP exists. Anyone with the address can
            then use what is granted to the public.
          </Hint>
        </div>
        {/* The server says what is out of range, not the browser's own bubble */}
        <form onSubmit={onSaveLimit} noValidate className="flex max-w-sm flex-col gap-3">
          <FormField
            label="Requests per minute per address"
            hint="From 10 to 600. An address that asks for more is refused until its minute is over."
            error={limitRefusal ?? undefined}
          >
            <TextInput
              type="number"
              min={10}
              max={600}
              value={text.limit}
              onChange={(event) => onText({ limit: event.target.value })}
            />
          </FormField>
          <div>
            <Button type="submit" disabled={waiting}>
              Save limit
            </Button>
          </div>
        </form>
        <CopyField
          label="Address"
          value={settings.address}
          note="Paste it into your LLM client where it asks for an MCP server."
        />
      </Panel>
      <Panel>
        <SectionTitle icon={<MessageSquare size={20} />}>What a client is told</SectionTitle>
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
  const [limitRefusal, setLimitRefusal] = useState<string | null>(null);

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

  /**
   * Runs `write`, which answers why the limit was refused, or null. `stored`
   * names the fields to show as stored; the others keep what is being written.
   */
  async function send(
    write: () => Promise<string | null>,
    stored: (now: Text) => Partial<Text> = () => ({}),
  ) {
    // A switch can still be pressed while a change is saved
    if (waiting) {
      return;
    }
    setMessage(null);
    setSaved(false);
    setWaiting(true);
    try {
      const refusal = await write();
      if (refusal !== null) {
        setLimitRefusal(refusal);
        return;
      }
      const now = shownText(await load());
      setText((written) => written && { ...written, ...stored(now) });
      setSaved(true);
    } catch {
      setMessage("Could not save the MCP settings. Try again.");
    } finally {
      setWaiting(false);
    }
  }

  async function update(change: McpSettingsChange) {
    await client.updateMcpSettings(change);
    return null;
  }

  function save(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const { name, instructions } = text!;
    // The template stays unstored, so that it follows the server name
    const own = instructions.trim() === settings!.default_instructions ? "" : instructions;
    void send(
      () => update({ server_name: name, instructions: own }),
      (now) => ({ name: now.name, instructions: now.instructions }),
    );
  }

  function saveWrittenLimit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setLimitRefusal(null);
    void send(
      () => saveLimit(client.updateMcpSettings, text!.limit),
      (now) => ({ limit: now.limit }),
    );
  }

  return (
    <PageLayout title="MCP" lead="How an LLM reaches this panel, and what it is told.">
      <div className="flex max-w-3xl flex-col gap-5">
        {settings && text && (
          <McpSettingsView
            settings={settings}
            text={text}
            limitRefusal={limitRefusal}
            waiting={waiting}
            onSwitch={(change) => void send(() => update(change))}
            onText={(change) => {
              setText({ ...text, ...change });
              setSaved(false);
              if (change.limit !== undefined) {
                setLimitRefusal(null);
              }
            }}
            onSave={save}
            onSaveLimit={saveWrittenLimit}
          />
        )}
        {message && <Message>{message}</Message>}
        {/* Always there, so that screen readers notice when it gets its text */}
        <p role="status">{saved && "Saved."}</p>
      </div>
    </PageLayout>
  );
}
