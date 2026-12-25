import { ApiError } from "@skali/client";
import { Button, FormField, Message, Panel, SectionTitle, TextArea, TextInput } from "@skali/kit";
import { useState, type FormEvent } from "react";

/** Where the list of the teams is, and how their pages are read. */
export interface Source {
  address: string;
  coach_headings: string[];
  other_headings: string[];
  pause_ms: number;
}

/** Why the server refused the settings, by its reason. */
const refusals: Record<string, string> = {
  address_invalid:
    "The address of the team list has to be a full one, beginning with http:// or https://.",
  coach_headings_empty: "Write at least one coach heading.",
  heading_in_both:
    "A heading is in both lists. Keep it in one of them; capitals and a colon at the end do not make it another heading.",
};

export function refusal(error: unknown): string {
  const reason = error instanceof ApiError ? error.reason : null;
  return refusals[reason ?? ""] ?? "Could not save the settings. Check the values and try again.";
}

/** The source as the fields show it: the headings one a line, the pause in seconds. */
export function fields(source: Source) {
  return {
    address: source.address,
    coachHeadings: source.coach_headings.join("\n"),
    otherHeadings: source.other_headings.join("\n"),
    pause: String(source.pause_ms / 1000),
  };
}

type Fields = ReturnType<typeof fields>;

export function values(shown: Fields): Source {
  return {
    address: shown.address,
    coach_headings: shown.coachHeadings.split("\n"),
    other_headings: shown.otherHeadings.split("\n"),
    pause_ms: Math.round(Number(shown.pause) * 1000),
  };
}

interface SourceFormProps {
  source: Source;
  /** Saves the source and gives it as saved. */
  save: (source: Source) => Promise<Source>;
}

export function SourceForm({ source, save }: SourceFormProps) {
  const [shown, setShown] = useState(() => fields(source));
  const [saved, setSaved] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const [waiting, setWaiting] = useState(false);

  function input(name: keyof Fields) {
    return {
      value: shown[name],
      onChange: (event: { target: { value: string } }) => {
        setShown({ ...shown, [name]: event.target.value });
        setSaved(false);
      },
    };
  }

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setSaved(false);
    setMessage(null);
    setWaiting(true);
    try {
      setShown(fields(await save(values(shown))));
      setSaved(true);
    } catch (error) {
      setMessage(refusal(error));
    }
    setWaiting(false);
  }

  return (
    <form onSubmit={submit} className="flex flex-col gap-4">
      <Panel>
        <SectionTitle>Team list</SectionTitle>
        <FormField
          label="Address of the team list"
          hint="The full address of the page that lists the teams, such as https://club.example/our-teams"
        >
          <TextInput
            required
            inputMode="url"
            spellCheck={false}
            autoComplete="off"
            autoCapitalize="none"
            {...input("address")}
          />
        </FormField>
      </Panel>

      <Panel>
        <SectionTitle>Headings on a team's page</SectionTitle>
        <div className="grid gap-4 sm:grid-cols-2">
          <FormField
            label="Coach headings"
            hint="One a line. The names under one of these are coaches."
          >
            <TextArea rows={6} {...input("coachHeadings")} />
          </FormField>
          <FormField label="Other headings" hint="One a line. One of these ends a list of coaches.">
            <TextArea rows={6} {...input("otherHeadings")} />
          </FormField>
        </div>
      </Panel>

      <Panel>
        <SectionTitle>Pace</SectionTitle>
        <FormField label="Pause between requests, in seconds">
          <TextInput type="number" required min={0} step="any" {...input("pause")} />
        </FormField>
      </Panel>

      {message && <Message>{message}</Message>}
      <div className="flex items-center gap-4">
        <Button type="submit" disabled={waiting}>
          Save settings
        </Button>
        {/* There from the start, so that a screen reader hears it fill */}
        <span role="status">{saved && "Saved."}</span>
      </div>
    </form>
  );
}
