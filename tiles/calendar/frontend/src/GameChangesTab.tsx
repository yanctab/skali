import { ApiError, type Client } from "@skali/client";
import {
  Button,
  FormField,
  Message,
  Note,
  Panel,
  SectionTitle,
  Select,
  TextInput,
} from "@skali/kit";
import { useEffect, useState, type FormEvent } from "react";
import { calendarTexts } from "./texts";

/** What `GET /admin/game-changes` answers. */
export interface GameChanges {
  responsible: number | null;
  /** In minutes. */
  margin: number;
  /** The margins the server takes, both included. */
  margin_range: { lowest: number; highest: number };
  /** Who can be picked. */
  users: { id: number; name: string }[];
  /** The responsible user, when they are not among those. */
  unavailable: { name: string; why: "disabled" | "no_address" | "no_tile" } | null;
}

/** What is said of a responsible user who gets no requests, by why. */
const lostTexts = {
  disabled: () => ({
    note: calendarTexts.responsibleLostDisabled,
    name: calendarTexts.responsibleNameDisabled,
  }),
  no_address: () => ({
    note: calendarTexts.responsibleLostNoAddress,
    name: calendarTexts.responsibleNameNoAddress,
  }),
  no_tile: () => ({
    note: calendarTexts.responsibleLostNoTile,
    name: calendarTexts.responsibleNameNoTile,
  }),
};

type Written = Pick<GameChanges, "responsible" | "margin">;

/** The minutes written in the margin's field; null when it is no margin. */
export function marginOf(written: string, range: GameChanges["margin_range"]): number | null {
  const minutes = Number(written);
  return written.trim() !== "" &&
    Number.isInteger(minutes) &&
    minutes >= range.lowest &&
    minutes <= range.highest
    ? minutes
    : null;
}

interface GameChangesFormProps {
  settings: GameChanges;
  save: (written: Written) => Promise<void>;
}

/** The responsible user and the tight margin. */
export function GameChangesForm({ settings, save }: GameChangesFormProps) {
  const { users, unavailable } = settings;
  const { lowest, highest } = settings.margin_range;
  const [picked, setPicked] = useState(String(settings.responsible ?? ""));
  const [margin, setMargin] = useState(String(settings.margin));
  const [tried, setTried] = useState(false);
  const [waiting, setWaiting] = useState(false);
  const [saved, setSaved] = useState(false);
  const [refused, setRefused] = useState<string | null>(null);
  const minutes = marginOf(margin, settings.margin_range);
  const lost = unavailable && lostTexts[unavailable.why]();

  async function submit(event: FormEvent) {
    event.preventDefault();
    setSaved(false);
    setRefused(null);
    setTried(true);
    if (minutes === null) return;
    setWaiting(true);
    try {
      await save({ responsible: picked ? Number(picked) : null, margin: minutes });
      setSaved(true);
    } catch (error) {
      const gone = error instanceof ApiError && error.reason === "responsible_invalid";
      setRefused(gone ? calendarTexts.responsibleRefused : calendarTexts.gameChangesUnsaved);
    }
    setWaiting(false);
  }

  return (
    <Panel>
      <form noValidate onSubmit={submit} className="flex flex-col items-start gap-4">
        <SectionTitle as="h2">{calendarTexts.gameChangesTitle}</SectionTitle>
        {lost && picked === String(settings.responsible) && <Note tone="error">{lost.note}</Note>}
        {users.length === 0 && <p>{calendarTexts.nobodyToPick}</p>}
        <FormField label={calendarTexts.responsibleUser} hint={calendarTexts.responsibleHint}>
          <Select value={picked} onChange={(event) => setPicked(event.target.value)}>
            <option value="">{calendarTexts.nobody}</option>
            {unavailable && lost && (
              <option value={String(settings.responsible)}>{lost.name(unavailable.name)}</option>
            )}
            {users.map((user) => (
              <option key={user.id} value={user.id}>
                {user.name}
              </option>
            ))}
          </Select>
        </FormField>
        <FormField
          label={calendarTexts.tightMargin}
          hint={calendarTexts.tightMarginHint(lowest, highest)}
          error={
            tried && minutes === null ? calendarTexts.marginInvalid(lowest, highest) : undefined
          }
        >
          <TextInput
            type="number"
            min={lowest}
            max={highest}
            value={margin}
            onChange={(event) => setMargin(event.target.value)}
          />
        </FormField>
        <Button type="submit" aria-disabled={waiting} aria-busy={waiting}>
          {calendarTexts.saveGameChanges}
        </Button>
        {/* There from the start, so that a screen reader hears it fill */}
        <p role="status">{saved && calendarTexts.gameChangesSaved}</p>
        {refused && <Message>{refused}</Message>}
      </form>
    </Panel>
  );
}

/** The Game changes tab. */
export function GameChangesTab({ client, moduleId }: { client: Client; moduleId: string }) {
  const [settings, setSettings] = useState<GameChanges | null>(null);
  const [unread, setUnread] = useState(false);

  useEffect(() => {
    client
      .readModule<GameChanges>(moduleId, "/admin/game-changes")
      .then(setSettings, () => setUnread(true));
  }, [client, moduleId]);

  return (
    <div className="flex max-w-2xl flex-col gap-4">
      {unread && <Message>{calendarTexts.gameChangesUnread}</Message>}
      {settings && (
        <GameChangesForm
          settings={settings}
          save={(written) => client.writeModule(moduleId, "PUT", "/admin/game-changes", written)}
        />
      )}
    </div>
  );
}
