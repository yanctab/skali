import {
  Button,
  FormField,
  Message,
  Panel,
  Row,
  RowList,
  SectionTitle,
  TextArea,
  type TilePageProps,
} from "@skali/kit";
import { useEffect, useState, type FormEvent } from "react";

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

/** The home venues, and beside them the venues of the games to come to tell them by. */
export function VenuesView(props: VenuesViewProps) {
  const { text, coming, saving, said, failed, onText, onSave } = props;
  return (
    <div className="flex flex-col gap-4">
      {failed && <Message>{failed}</Message>}
      <div className="grid items-start gap-6 md:grid-cols-2">
        {/* Not before they are read: saving an empty box would remove them */}
        {text !== null && (
          <form onSubmit={onSave} className="flex flex-col items-start gap-3">
            <div className="self-stretch">
              <FormField
                label="Home venues"
                hint="One a line. A game is a home game when its venue contains one of them."
              >
                <TextArea rows={6} value={text} onChange={(event) => onText(event.target.value)} />
              </FormField>
            </div>
            <Button type="submit" disabled={saving}>
              Save venues
            </Button>
            <p role="status" className={said ? "" : "sr-only"}>
              {said}
            </p>
          </form>
        )}
        {coming && (
          <section className="flex flex-col gap-2">
            <SectionTitle as="h2">Venues in the next 8 weeks</SectionTitle>
            {coming.length === 0 ? (
              <p>No games with a venue are stored for the next 8 weeks.</p>
            ) : (
              <Panel>
                <RowList>
                  {coming.map(({ venue, count }) => (
                    <Row
                      key={venue}
                      lead={
                        <>
                          <span className="text-lg font-semibold">{count}</span>
                          <span className="text-sm text-muted">
                            {count === 1 ? "game" : "games"}
                          </span>
                        </>
                      }
                      title={venue}
                    />
                  ))}
                </RowList>
              </Panel>
            )}
          </section>
        )}
      </div>
    </div>
  );
}

export function Venues({ client, moduleId }: Pick<TilePageProps, "client" | "moduleId">) {
  const [text, setText] = useState<string | null>(null);
  const [coming, setComing] = useState<Coming[] | null>(null);
  const [saving, setSaving] = useState(false);
  const [said, setSaid] = useState<string | null>(null);
  const [failed, setFailed] = useState<string | false>(false);

  useEffect(() => {
    const unread = () => setFailed("The venues could not be loaded. Reload the page to try again.");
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
      setSaid("Venues saved.");
    } catch {
      setFailed("Could not save the venues. Try again.");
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
