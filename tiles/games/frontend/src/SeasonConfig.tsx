import { ApiError } from "@skali/client";
import { Button, FormField, Message, Tabs, TextInput } from "@skali/kit";
import { useState, type FormEvent } from "react";

/** Where the games of a season come from. */
export interface Source {
  kind: "svenskalag";
  url: string;
  team_suffix: string;
  cup_words: string[];
  timezone: string;
}

interface SeasonConfigProps {
  /** Null until an admin has chosen it. */
  source: Source | null;
  /** Stores a source and gives it as stored. Without it the form is read-only. */
  save?: (source: Source) => Promise<Source>;
}

/** Why the server refused a source, by its reason. */
const refusals: Record<string, string> = {
  url_not_https: "The calendar address has to start with https:// or webcal://.",
  timezone_unknown: "That timezone is not known. Write it like Europe/Stockholm.",
};

function refusal(error: unknown): string {
  const reason = error instanceof ApiError ? error.reason : null;
  return refusals[reason ?? ""] ?? "Could not save the source. Try again.";
}

/** The source as the fields show it. */
function fields(source: Source | null) {
  return {
    url: source?.url ?? "",
    teamSuffix: source?.team_suffix ?? "",
    cupWords: source?.cup_words.join(", ") ?? "",
    timezone: source?.timezone ?? "Europe/Stockholm",
  };
}

/** The settings of a season: a tab for each source kind. */
export function SeasonConfig({ source, save }: SeasonConfigProps) {
  const [values, setValues] = useState(() => fields(source));
  const [saved, setSaved] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const [waiting, setWaiting] = useState(false);

  function input(name: keyof typeof values) {
    return {
      value: values[name],
      readOnly: !save,
      spellCheck: false,
      autoComplete: "off",
      onChange: (event: { target: { value: string } }) => {
        setValues({ ...values, [name]: event.target.value });
        setSaved(false);
      },
    };
  }

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!save) return;
    setSaved(false);
    setMessage(null);
    setWaiting(true);
    try {
      const stored = await save({
        kind: "svenskalag",
        url: values.url,
        team_suffix: values.teamSuffix,
        cup_words: values.cupWords.split(","),
        timezone: values.timezone,
      });
      setValues(fields(stored));
      setSaved(true);
    } catch (error) {
      setMessage(refusal(error));
    }
    setWaiting(false);
  }

  const svenskalag = (
    <form onSubmit={submit} className="flex max-w-sm flex-col gap-4">
      {message && <Message>{message}</Message>}
      <FormField label="Calendar address">
        <TextInput inputMode="url" autoCapitalize="none" {...input("url")} />
      </FormField>
      <FormField label="Team suffix">
        <TextInput {...input("teamSuffix")} />
      </FormField>
      <FormField label="Cup words, separated by commas">
        <TextInput {...input("cupWords")} />
      </FormField>
      <FormField label="Timezone">
        <TextInput autoCapitalize="none" {...input("timezone")} />
      </FormField>
      {save && (
        <div className="flex items-center gap-4">
          <Button type="submit" disabled={waiting}>
            Save source
          </Button>
          {/* There from the start, so that a screen reader hears it fill */}
          <span role="status">{saved && "Saved."}</span>
        </div>
      )}
    </form>
  );

  return (
    <Tabs label="Source" tabs={[{ id: "svenskalag", label: "Svenskalag", content: svenskalag }]} />
  );
}
