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
import { teamsTexts } from "./texts";

/** Where the list of the teams is, and how their pages are read. */
export interface Source {
  address: string;
  coach_headings: string[];
  other_headings: string[];
  pause_ms: number;
}

/** Why the server refused the settings, by its reason. */
export function refusal(error: unknown): string {
  const reason = error instanceof ApiError ? error.reason : null;
  if (reason === "address_invalid") return teamsTexts.addressInvalid;
  if (reason === "coach_headings_empty") return teamsTexts.coachHeadingsEmpty;
  if (reason === "heading_in_both") return teamsTexts.headingInBoth;
  return teamsTexts.settingsSaveFailed;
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
  return (
    <ConfirmDialog confirmLabel={teamsTexts.saveAddress} onConfirm={onConfirm} onCancel={onCancel}>
      {teamsTexts.askElsewhere(teams)}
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
        setOutcome(teamsTexts.saved);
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
        <SectionTitle icon={<List size={20} />}>{teamsTexts.teamList}</SectionTitle>
        <FormField label={teamsTexts.address} hint={teamsTexts.addressHint}>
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
        <SectionTitle icon={<Heading size={20} />}>{teamsTexts.headings}</SectionTitle>
        <div className="grid gap-4 sm:grid-cols-2">
          <FormField label={teamsTexts.coachHeadings} hint={teamsTexts.coachHeadingsHint}>
            <TextArea rows={6} {...input("coachHeadings")} />
          </FormField>
          <FormField label={teamsTexts.otherHeadings} hint={teamsTexts.otherHeadingsHint}>
            <TextArea rows={6} {...input("otherHeadings")} />
          </FormField>
        </div>
      </Panel>

      <Panel>
        <SectionTitle icon={<Timer size={20} />}>{teamsTexts.pace}</SectionTitle>
        <FormField label={teamsTexts.pause}>
          <TextInput type="number" required min={0} step="any" {...input("pause")} />
        </FormField>
      </Panel>

      {message && <Message>{message}</Message>}
      <div className="flex items-center gap-4">
        <Button type="submit" aria-disabled={waiting}>
          {teamsTexts.saveSettings}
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
            setOutcome(teamsTexts.notSaved);
          }}
        />
      )}
    </form>
  );
}
