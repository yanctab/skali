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
  /** Who can be picked. */
  users: { id: number; name: string }[];
}

type Written = Pick<GameChanges, "responsible" | "margin">;

/** The minutes written in the margin's field; null when it is no margin. */
export function marginOf(written: string): number | null {
  const minutes = Number(written);
  return written.trim() !== "" && Number.isInteger(minutes) && minutes >= 0 && minutes <= 240
    ? minutes
    : null;
}

interface GameChangesFormProps {
  settings: GameChanges;
  save: (written: Written) => Promise<void>;
}

/** The responsible user and the tight margin. */
export function GameChangesForm({ settings, save }: GameChangesFormProps) {
  const { users } = settings;
  const lost =
    settings.responsible !== null && !users.some((user) => user.id === settings.responsible);
  const [picked, setPicked] = useState(lost ? "" : String(settings.responsible ?? ""));
  const [margin, setMargin] = useState(String(settings.margin));
  const [tried, setTried] = useState(false);
  const [waiting, setWaiting] = useState(false);
  const [saved, setSaved] = useState(false);
  const [refused, setRefused] = useState<string | null>(null);
  const minutes = marginOf(margin);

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
        {lost && !saved && <Note tone="error">{calendarTexts.responsibleLost}</Note>}
        {users.length === 0 && <p>{calendarTexts.nobodyToPick}</p>}
        <FormField label={calendarTexts.responsibleUser} hint={calendarTexts.responsibleHint}>
          <Select value={picked} onChange={(event) => setPicked(event.target.value)}>
            <option value="">{calendarTexts.nobody}</option>
            {users.map((user) => (
              <option key={user.id} value={user.id}>
                {user.name}
              </option>
            ))}
          </Select>
        </FormField>
        <FormField
          label={calendarTexts.tightMargin}
          hint={calendarTexts.tightMarginHint}
          error={tried && minutes === null ? calendarTexts.marginInvalid : undefined}
        >
          <TextInput
            type="number"
            min={0}
            max={240}
            value={margin}
            onChange={(event) => setMargin(event.target.value)}
          />
        </FormField>
        <Button type="submit" disabled={waiting}>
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
