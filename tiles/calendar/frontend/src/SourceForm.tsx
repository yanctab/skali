import { ApiError } from "@skali/client";
import { Button, Checkbox, FormField, Message, TextInput } from "@skali/kit";
import { useState, type FormEvent } from "react";
import { calendarTexts } from "./texts";

/** A source as it is written. */
export interface Source {
  name: string;
  sync_daily: boolean;
  kind: "svenskalag";
  /** It can carry a private key, so only an admin is given it. */
  url: string;
  team_suffix: string;
  cup_words: string[];
  practice_words: string[];
}

/** Why the server refused a source. */
export function refusal(error: unknown): string {
  const reason = error instanceof ApiError ? error.reason : null;
  if (reason === "name_empty") return calendarTexts.sourceNameEmpty;
  if (reason === "name_taken") return calendarTexts.sourceNameTaken;
  if (reason === "url_not_https") return calendarTexts.sourceUrlNotHttps;
  return calendarTexts.sourceNotSaved;
}

/** The source as the fields show it; for a new one, what it starts with. */
export function fields(source: Source | null) {
  return {
    name: source?.name ?? "",
    syncDaily: source?.sync_daily ?? true,
    url: source?.url ?? "",
    teamSuffix: source?.team_suffix ?? "",
    cupWords: source?.cup_words.join(", ") ?? "",
    practiceWords: source?.practice_words.join(", ") ?? "träning",
  };
}

type Fields = ReturnType<typeof fields>;

/** What the server is sent: it trims the words and leaves out empty ones. */
export function values(fields: Fields): Source {
  return {
    name: fields.name,
    sync_daily: fields.syncDaily,
    kind: "svenskalag",
    url: fields.url,
    team_suffix: fields.teamSuffix,
    cup_words: fields.cupWords.split(","),
    practice_words: fields.practiceWords.split(","),
  };
}

interface SourceFormProps {
  /** Null for a new one. */
  source: Source | null;
  save: (source: Source) => Promise<void>;
  cancel?: () => void;
}

export function SourceForm({ source, save, cancel }: SourceFormProps) {
  const [form, setForm] = useState(() => fields(source));
  const [message, setMessage] = useState<string | null>(null);
  const [waiting, setWaiting] = useState(false);

  function input(name: Exclude<keyof Fields, "syncDaily">) {
    return {
      value: form[name],
      spellCheck: false,
      autoComplete: "off",
      onChange: (event: { target: { value: string } }) =>
        setForm({ ...form, [name]: event.target.value }),
    };
  }

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setMessage(null);
    setWaiting(true);
    try {
      await save(values(form));
    } catch (error) {
      setMessage(refusal(error));
      setWaiting(false);
    }
  }

  return (
    <form onSubmit={submit} className="flex max-w-sm flex-col gap-4">
      {message && <Message>{message}</Message>}
      <FormField label={calendarTexts.sourceName}>
        <TextInput required {...input("name")} />
      </FormField>
      <FormField label={calendarTexts.sourceUrl} hint={calendarTexts.sourceUrlHint}>
        <TextInput required inputMode="url" autoCapitalize="none" {...input("url")} />
      </FormField>
      <FormField label={calendarTexts.teamSuffix} hint={calendarTexts.teamSuffixHint}>
        <TextInput {...input("teamSuffix")} />
      </FormField>
      <FormField label={calendarTexts.cupWords} hint={calendarTexts.cupWordsHint}>
        <TextInput {...input("cupWords")} />
      </FormField>
      <FormField label={calendarTexts.practiceWords} hint={calendarTexts.practiceWordsHint}>
        <TextInput {...input("practiceWords")} />
      </FormField>
      <Checkbox
        label={calendarTexts.syncEveryDay}
        checked={form.syncDaily}
        onChange={(event) => setForm({ ...form, syncDaily: event.target.checked })}
      />
      <div className="flex items-center gap-2">
        <Button type="submit" aria-disabled={waiting}>
          {source ? calendarTexts.saveSource : calendarTexts.addSource}
        </Button>
        {cancel && (
          <Button variant="quiet" onClick={cancel}>
            {calendarTexts.cancelForm}
          </Button>
        )}
      </div>
    </form>
  );
}
