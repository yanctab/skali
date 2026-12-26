// The settings that hold for the whole of skali, today its one timezone.

import type { Settings } from "@skali/client";
import {
  Button,
  FormField,
  Hint,
  Message,
  PageLayout,
  Panel,
  SectionTitle,
  TextInput,
} from "@skali/kit";
import { Clock } from "lucide-react";
import { useEffect, useId, useState, type FormEvent } from "react";
import { client } from "./client";

/** The names to choose from; the browser leaves out `UTC`. */
const timezones = [...Intl.supportedValuesOf("timeZone"), "UTC"];

/** The time it is in the zone, such as `Sunday 27 December, 02:05`; null if it is no zone. */
function localTime(timeZone: string, now: Date): string | null {
  let format;
  try {
    format = new Intl.DateTimeFormat("en-GB", {
      timeZone,
      weekday: "long",
      day: "numeric",
      month: "long",
      hour: "2-digit",
      minute: "2-digit",
    });
  } catch {
    return null;
  }
  const part = Object.fromEntries(format.formatToParts(now).map((p) => [p.type, p.value]));
  return `${part.weekday} ${part.day} ${part.month}, ${part.hour}:${part.minute}`;
}

export async function saveTimezone(
  update: (change: Settings) => Promise<void>,
  written: string,
): Promise<void> {
  await update({ timezone: written });
}

interface GeneralSettingsViewProps {
  /** What the field holds. */
  written: string;
  now: Date;
  waiting: boolean;
  onWrite: (written: string) => void;
  onSave: (event: FormEvent<HTMLFormElement>) => void;
}

export function GeneralSettingsView(props: GeneralSettingsViewProps) {
  const { written, now, waiting, onWrite, onSave } = props;
  const list = useId();
  const time = localTime(written, now);
  return (
    <Panel>
      <SectionTitle icon={<Clock size={20} />}>Time</SectionTitle>
      <form onSubmit={onSave} className="flex flex-col gap-5">
        <div className="flex flex-wrap items-start gap-x-8 gap-y-4">
          <div className="w-full max-w-sm">
            <FormField
              label="Timezone"
              hint="To see other choices, clear the field and type a city, such as Auckland."
            >
              <TextInput
                list={list}
                autoComplete="off"
                autoCapitalize="none"
                spellCheck={false}
                value={written}
                onChange={(event) => onWrite(event.target.value)}
              />
            </FormField>
            <datalist id={list}>
              {timezones.map((name) => (
                <option key={name} value={name} />
              ))}
            </datalist>
          </div>
          {time && (
            <div className="flex flex-col gap-1.5">
              <Hint>Local time there</Hint>
              <p className="font-semibold">{time}</p>
            </div>
          )}
        </div>
        <div>
          <Button type="submit" disabled={waiting}>
            Save
          </Button>
        </div>
      </form>
    </Panel>
  );
}

/** The time now, kept up to date. */
function useNow(): Date {
  const [now, setNow] = useState(() => new Date());
  useEffect(() => {
    const timer = setInterval(() => setNow(new Date()), 5000);
    return () => clearInterval(timer);
  }, []);
  return now;
}

export function GeneralPage() {
  // Null until it is loaded
  const [settings, setSettings] = useState<Settings | null>(null);
  const [written, setWritten] = useState("");
  const [message, setMessage] = useState<string | null>(null);
  const [saved, setSaved] = useState(false);
  const [waiting, setWaiting] = useState(false);
  const now = useNow();

  useEffect(() => {
    client
      .settings()
      .then((stored) => {
        setSettings(stored);
        setWritten(stored.timezone);
      })
      .catch(() => setMessage("Could not load the settings. Reload the page."));
  }, []);

  async function save(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setMessage(null);
    setSaved(false);
    setWaiting(true);
    try {
      await saveTimezone(client.updateSettings, written);
      const stored = await client.settings();
      setSettings(stored);
      setWritten(stored.timezone);
      setSaved(true);
    } catch {
      setMessage("Could not save the timezone. Try again.");
    } finally {
      setWaiting(false);
    }
  }

  return (
    <PageLayout title="General" lead="Settings that every tile goes by.">
      <div className="flex max-w-3xl flex-col gap-5">
        {settings ? (
          <GeneralSettingsView
            written={written}
            now={now}
            waiting={waiting}
            onWrite={(text) => {
              setWritten(text);
              setSaved(false);
            }}
            onSave={(event) => void save(event)}
          />
        ) : (
          <Panel>{message ? <Message>{message}</Message> : <p>Loading the settings.</p>}</Panel>
        )}
        {settings && message && <Message>{message}</Message>}
        {/* Always there, so that screen readers notice when it gets its text */}
        <p role="status">{saved && "Saved."}</p>
      </div>
    </PageLayout>
  );
}
