import { ApiError } from "@skali/client";
import {
  Button,
  ConfirmDialog,
  FormField,
  Heading,
  List,
  Message,
  Panel,
  SectionTitle,
  TextArea,
  TextInput,
  Timer,
} from "@skali/kit";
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

/** Saves the source and gives it as saved; `confirmed` for one on another website. */
type Save = (source: Source, confirmed: boolean) => Promise<Source>;

/**
 * Saves the source. Where the server asks to have another website confirmed,
 * nothing is saved, and what is given back is the number of teams to ask about.
 */
export async function attempt(
  save: Save,
  crawledTeams: () => Promise<number>,
  source: Source,
  confirmed: boolean,
): Promise<{ saved: Source } | { ask: number }> {
  try {
    return { saved: await save(source, confirmed) };
  } catch (error) {
    if (error instanceof ApiError && error.reason === "address_elsewhere") {
      return { ask: await crawledTeams() };
    }
    throw error;
  }
}

interface ElsewhereProps {
  /** How many teams are read from the website of the saved address. */
  teams: number;
  onConfirm: () => void;
  onCancel: () => void;
}

/** What is asked before the address moves to another website. */
export function ElsewhereQuestion({ teams, onConfirm, onCancel }: ElsewhereProps) {
  const [those, are, them] = teams === 1 ? ["team", "is", "it"] : ["teams", "are", "them"];
  return (
    <ConfirmDialog confirmLabel="Save address" onConfirm={onConfirm} onCancel={onCancel}>
      {`This address is on another website. A sync reads the list there, and of the ${teams} ${those} from the current website, those that are not on it ${are} delisted: members and LLMs no longer see ${them}. Save the address?`}
    </ConfirmDialog>
  );
}

interface SourceFormProps {
  source: Source;
  save: Save;
  /** How many teams another website's list would delist. */
  crawledTeams: () => Promise<number>;
}

export function SourceForm({ source, save, crawledTeams }: SourceFormProps) {
  const [shown, setShown] = useState(() => fields(source));
  // What the line beside the button says of the last save
  const [outcome, setOutcome] = useState("");
  // The number of teams in the open question about another website
  const [ask, setAsk] = useState<number | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const [waiting, setWaiting] = useState(false);

  function input(name: keyof Fields) {
    return {
      value: shown[name],
      onChange: (event: { target: { value: string } }) => {
        setShown({ ...shown, [name]: event.target.value });
        setOutcome("");
      },
    };
  }

  async function store(confirmed: boolean) {
    setOutcome("");
    setMessage(null);
    setWaiting(true);
    try {
      const done = await attempt(save, crawledTeams, values(shown), confirmed);
      if ("ask" in done) setAsk(done.ask);
      else {
        setShown(fields(done.saved));
        setOutcome("Saved.");
      }
    } catch (error) {
      setMessage(refusal(error));
    }
    setWaiting(false);
  }

  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    store(false);
  }

  return (
    <form onSubmit={submit} className="flex flex-col gap-4">
      <Panel>
        <SectionTitle icon={<List size={20} />}>Team list</SectionTitle>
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
        <SectionTitle icon={<Heading size={20} />}>Headings on a team's page</SectionTitle>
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
        <SectionTitle icon={<Timer size={20} />}>Pace</SectionTitle>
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
        <span role="status">{outcome}</span>
      </div>
      {ask !== null && (
        <ElsewhereQuestion
          teams={ask}
          onConfirm={() => {
            setAsk(null);
            store(true);
          }}
          onCancel={() => {
            setAsk(null);
            setOutcome("Not saved.");
          }}
        />
      )}
    </form>
  );
}
