import { ApiError } from "@skali/client";
import { Button, Checkbox, FormField, Message, TextInput } from "@skali/kit";
import { useState, type FormEvent } from "react";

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
  timezone: string;
}

/** Why the server refused a source, by its reason. */
const refusals: Record<string, string> = {
  name_empty: "The source needs a name.",
  name_taken: "Another source already has this name.",
  url_not_https: "The calendar address has to start with https:// or webcal://.",
  timezone_unknown: "That timezone is not known. Write it like Europe/Stockholm.",
};

export function refusal(error: unknown): string {
  const reason = error instanceof ApiError ? error.reason : null;
  return refusals[reason ?? ""] ?? "Could not save the source. Try again.";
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
    timezone: source?.timezone ?? "Europe/Stockholm",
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
    timezone: fields.timezone,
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
      <FormField label="Name">
        <TextInput required {...input("name")} />
      </FormField>
      <FormField
        label="Calendar address"
        hint="From Svenskalag. It can hold a private key, so share it with no one."
      >
        <TextInput required inputMode="url" autoCapitalize="none" {...input("url")} />
      </FormField>
      <FormField
        label="Team suffix"
        hint="What the calendar adds to a team's name, such as the club's."
      >
        <TextInput {...input("teamSuffix")} />
      </FormField>
      <FormField
        label="Cup words"
        hint="A title with one of these is a cup. Separate them with commas."
      >
        <TextInput {...input("cupWords")} />
      </FormField>
      <FormField
        label="Practice words"
        hint="A title with one of these is a practice. Separate them with commas."
      >
        <TextInput {...input("practiceWords")} />
      </FormField>
      <FormField label="Timezone" hint="Of the times in the calendar.">
        <TextInput autoCapitalize="none" {...input("timezone")} />
      </FormField>
      <Checkbox
        label="Sync every day"
        checked={form.syncDaily}
        onChange={(event) => setForm({ ...form, syncDaily: event.target.checked })}
      />
      <div className="flex items-center gap-2">
        <Button type="submit" disabled={waiting}>
          {source ? "Save source" : "Add source"}
        </Button>
        {cancel && (
          <Button variant="quiet" onClick={cancel}>
            Cancel
          </Button>
        )}
      </div>
    </form>
  );
}
