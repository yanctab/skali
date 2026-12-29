// The settings that hold for the whole of skali: its mail server and its one timezone.

import { ApiError, type Settings, type SettingsChange } from "@skali/client";
import {
  Button,
  dateFormat,
  dayAndTime,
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
import { LanguageSettings } from "./LanguageSettings";
import { client } from "./client";
import { MailSettingsPart } from "./MailSettings";
import { generalTexts } from "./texts/general";

/** The names to choose from; the browser leaves out `UTC`. */
const timezones = [...Intl.supportedValuesOf("timeZone"), "UTC"];

/**
 * The zone as the list spells it, for a name that is in it in any letter case; null for
 * any other name. The browser takes any case, the server only the list's.
 */
export function knownZone(written: string): string | null {
  const name = written.trim().toLowerCase();
  return timezones.find((zone) => zone.toLowerCase() === name) ?? null;
}

/** The time it is in the zone, such as `Sunday 27 December, 02:05`; null if it is no zone. */
function localTime(timeZone: string, now: Date): string | null {
  let format;
  try {
    format = dateFormat({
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
  return dayAndTime(
    `${part.weekday} ${part.day} ${part.month}`,
    `${part.hour}:${part.minute}`,
    ", ",
  );
}

/** Saves the zone as the list spells it, else as written; answers why it was refused, or null. */
export async function saveTimezone(
  update: (change: SettingsChange) => Promise<void>,
  written: string,
): Promise<string | null> {
  try {
    await update({ timezone: knownZone(written) ?? written });
    return null;
  } catch (error) {
    if (error instanceof ApiError && error.reason === "timezone_unknown") {
      return generalTexts.unknownTimezone;
    }
    throw error;
  }
}

interface GeneralSettingsViewProps {
  /** What the field holds. */
  written: string;
  now: Date;
  /** Why the last save was refused, or null. */
  refusal: string | null;
  waiting: boolean;
  onWrite: (written: string) => void;
  onSave: (event: FormEvent<HTMLFormElement>) => void;
}

export function GeneralSettingsView(props: GeneralSettingsViewProps) {
  const { written, now, refusal, waiting, onWrite, onSave } = props;
  const list = useId();
  const zone = knownZone(written);
  const time = zone && localTime(zone, now);
  return (
    <Panel>
      <SectionTitle icon={<Clock size={20} />}>{generalTexts.time}</SectionTitle>
      <form onSubmit={onSave} className="flex flex-col gap-5">
        <div className="flex flex-wrap items-start gap-x-8 gap-y-4">
          <div className="w-full max-w-sm">
            <FormField
              label={generalTexts.timezone}
              hint={generalTexts.timezoneHint}
              error={refusal ?? undefined}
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
              <Hint>{generalTexts.localTime}</Hint>
              <p className="font-semibold">{time}</p>
            </div>
          )}
        </div>
        <div>
          <Button type="submit" aria-disabled={waiting}>
            {generalTexts.save}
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
  const [refusal, setRefusal] = useState<string | null>(null);
  const [waiting, setWaiting] = useState(false);
  const now = useNow();

  useEffect(() => {
    client
      .settings()
      .then((stored) => {
        setSettings(stored);
        setWritten(stored.timezone);
      })
      .catch(() => setMessage(generalTexts.loadFailed));
  }, []);

  async function save(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    // Save can still be pressed while the zone is saved
    if (waiting) {
      return;
    }
    setMessage(null);
    setRefusal(null);
    setSaved(false);
    setWaiting(true);
    try {
      const refused = await saveTimezone(client.updateSettings, written);
      if (refused !== null) {
        setRefusal(refused);
        return;
      }
      const stored = await client.settings();
      setSettings(stored);
      setWritten(stored.timezone);
      setSaved(true);
    } catch {
      setMessage(generalTexts.saveFailed);
    } finally {
      setWaiting(false);
    }
  }

  return (
    <PageLayout title={generalTexts.title} lead={generalTexts.lead}>
      <div className="flex max-w-3xl flex-col gap-5">
        <MailSettingsPart />
        {settings ? (
          <GeneralSettingsView
            written={written}
            now={now}
            refusal={refusal}
            waiting={waiting}
            onWrite={(text) => {
              setWritten(text);
              setRefusal(null);
              setSaved(false);
            }}
            onSave={(event) => void save(event)}
          />
        ) : (
          <Panel>{message ? <Message>{message}</Message> : <p>{generalTexts.loading}</p>}</Panel>
        )}
        {settings && message && <Message>{message}</Message>}
        {/* Always there, so that screen readers notice when it gets its text */}
        <p role="status">{saved && generalTexts.saved}</p>
        {settings && <LanguageSettings inForce={settings.language} />}
      </div>
    </PageLayout>
  );
}
