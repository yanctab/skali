import {
  Button,
  FormField,
  LeadNote,
  MapPin,
  Message,
  Panel,
  Row,
  RowList,
  SectionTitle,
  TextArea,
  type TilePageProps,
} from "@skali/kit";
import { useEffect, useState, type FormEvent } from "react";
import { calendarTexts } from "../texts";

const SETTINGS = "/admin/weekend-post/settings";

interface Settings {
  home_venues: string[];
}

/** A venue of the games to come, with how many of them are there. */
interface Coming {
  venue: string;
  count: number;
}

interface VenuesViewProps {
  /** The home venues as written, one a line; null until they are read. */
  text: string | null;
  /** Null until they are read. */
  coming: Coming[] | null;
  saving: boolean;
  /** What a save said when it worked. */
  said: string | null;
  /** What went wrong, if anything. */
  failed: string | false;
  onText: (text: string) => void;
  onSave: (event: FormEvent<HTMLFormElement>) => void;
}

/** The home venues, and below them the venues of the games to come to tell them by. */
export function VenuesView(props: VenuesViewProps) {
  const { text, coming, saving, said, failed, onText, onSave } = props;
  return (
    <Panel>
      <SectionTitle icon={<MapPin size={20} />}>{calendarTexts.venuesTitle}</SectionTitle>
      {failed && <Message>{failed}</Message>}
      {/* Not before they are read: saving an empty box would remove them */}
      {text !== null && (
        <form onSubmit={onSave} className="flex flex-col items-start gap-3">
          <div className="self-stretch">
            <FormField label={calendarTexts.setupVenues} hint={calendarTexts.homeVenuesHint}>
              <TextArea rows={6} value={text} onChange={(event) => onText(event.target.value)} />
            </FormField>
          </div>
          <Button type="submit" aria-disabled={saving}>
            {calendarTexts.saveVenues}
          </Button>
          <p role="status" className={said ? "" : "sr-only"}>
            {said}
          </p>
        </form>
      )}
      {coming && (
        <section className="flex flex-col gap-2">
          <SectionTitle as="h3">{calendarTexts.comingVenues}</SectionTitle>
          {coming.length === 0 ? (
            <p className="text-muted">{calendarTexts.noComingVenues}</p>
          ) : (
            <RowList>
              {coming.map(({ venue, count }) => (
                <Row
                  key={venue}
                  lead={
                    <>
                      {count}
                      <LeadNote>{calendarTexts.venueGames(count)}</LeadNote>
                    </>
                  }
                  title={venue}
                />
              ))}
            </RowList>
          )}
        </section>
      )}
    </Panel>
  );
}

export function Venues({
  client,
  moduleId,
  onSaved,
}: Pick<TilePageProps, "client" | "moduleId"> & { onSaved?: () => void }) {
  const [text, setText] = useState<string | null>(null);
  const [coming, setComing] = useState<Coming[] | null>(null);
  const [saving, setSaving] = useState(false);
  const [said, setSaid] = useState<string | null>(null);
  const [failed, setFailed] = useState<string | false>(false);

  useEffect(() => {
    const unread = () => setFailed(calendarTexts.venuesUnread);
    client
      .readModule<Settings>(moduleId, SETTINGS)
      .then(({ home_venues }) => setText(home_venues.join("\n")), unread);
    client
      .readModule<{ venues: Coming[] }>(moduleId, "/admin/weekend-post/venues")
      .then(({ venues }) => setComing(venues), unread);
  }, [client, moduleId]);

  async function save(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setSaid(null);
    setFailed(false);
    setSaving(true);
    try {
      const home_venues = (text ?? "").split("\n");
      await client.writeModule(moduleId, "PUT", SETTINGS, { home_venues });
      // Read back: the server drops blanks and repeats
      const stored = await client.readModule<Settings>(moduleId, SETTINGS);
      setText(stored.home_venues.join("\n"));
      setSaid(calendarTexts.venuesSaved);
      onSaved?.();
    } catch {
      setFailed(calendarTexts.venuesNotSaved);
    }
    setSaving(false);
  }

  return (
    <VenuesView
      text={text}
      coming={coming}
      saving={saving}
      said={said}
      failed={failed}
      onText={(written) => {
        setText(written);
        setSaid(null);
      }}
      onSave={save}
    />
  );
}
