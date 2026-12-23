import { ApiError } from "@skali/client";
import {
  Button,
  FormField,
  Message,
  PageLayout,
  Select,
  TextInput,
  type TilePageProps,
} from "@skali/kit";
import { useCallback, useEffect, useState, type FormEvent } from "react";
import { PlannedDates, type SyncDate } from "./PlannedDates";
import { SeasonConfig, type Source } from "./SeasonConfig";

interface Season {
  id: number;
  name: string;
  starts_on: string;
  ends_on: string;
  source: Source | null;
  sync_dates: SyncDate[];
}

/** What the server says a season of the picked half year would be. */
type Defaults = Pick<Season, "name" | "starts_on" | "ends_on">;

/** Why the server refused a season, by its reason. */
const refusals: Record<string, string> = {
  name_taken: "Another season already has this name.",
  name_empty: "The season needs a name.",
  year_invalid: "Choose a year from 2000 to 2099.",
};

function refusal(error: unknown): string {
  const reason = error instanceof ApiError ? error.reason : null;
  return refusals[reason ?? ""] ?? "Could not create the season. Try again.";
}

/** The first season that has not begun. */
function nextHalf(today: Date) {
  const year = today.getFullYear();
  return today.getMonth() < 6 ? { half: "autumn", year } : { half: "spring", year: year + 1 };
}

export function AdminPage({ client, moduleId }: TilePageProps) {
  const [seasons, setSeasons] = useState<Season[] | null>(null);
  const [failed, setFailed] = useState(false);
  const [half, setHalf] = useState(() => nextHalf(new Date()).half);
  const [year, setYear] = useState(() => String(nextHalf(new Date()).year));
  const [defaults, setDefaults] = useState<Defaults | null>(null);
  // Null while the admin has not written one: the default name then shows
  const [name, setName] = useState<string | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const [waiting, setWaiting] = useState(false);
  // The season whose settings are open
  const [openId, setOpenId] = useState<number | null>(null);

  const load = useCallback(
    () =>
      client.readModule<{ seasons: Season[] }>(moduleId, "/admin/seasons").then(
        (answer) => {
          setSeasons(answer.seasons);
          setFailed(false);
        },
        () => setFailed(true),
      ),
    [client, moduleId],
  );

  useEffect(() => void load(), [load]);

  useEffect(() => {
    // An answer for an earlier pick is dropped
    let current = true;
    setDefaults(null);
    const query = new URLSearchParams({ half, year });
    client.readModule<Defaults>(moduleId, `/admin/seasons/defaults?${query}`).then(
      (answer) => current && setDefaults(answer),
      // A year no season can be in: the year field says so on sending
      () => {},
    );
    return () => {
      current = false;
    };
  }, [client, moduleId, half, year]);

  const shownName = name ?? defaults?.name ?? "";

  /** Stores a setting of a season and gives the season as stored. */
  async function saveSetting(id: number, setting: string, value: unknown): Promise<Season> {
    await client.writeModule(moduleId, "PUT", `/admin/seasons/${id}/${setting}`, value);
    // Read back: the server tidies what it stores
    const answer = await client.readModule<{ seasons: Season[] }>(moduleId, "/admin/seasons");
    setSeasons(answer.seasons);
    return answer.seasons.find((season) => season.id === id)!;
  }

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setMessage(null);
    setWaiting(true);
    try {
      const season = { half, year: Number(year), name: shownName };
      await client.writeModule(moduleId, "POST", "/admin/seasons", season);
      setName(null);
      await load();
    } catch (error) {
      setMessage(refusal(error));
    }
    setWaiting(false);
  }

  return (
    <PageLayout title="Games settings">
      <div className="flex flex-col gap-4">
        {failed && <Message>The seasons could not be loaded.</Message>}
        {seasons?.length === 0 && <p>No seasons yet.</p>}
        {seasons && seasons.length > 0 && (
          <ul aria-label="Seasons" className="flex flex-col gap-2">
            {seasons.map((season) => (
              <li key={season.id} className="flex flex-col gap-2">
                <div className="flex flex-wrap items-center gap-2">
                  <span>
                    <strong>{season.name}</strong>: {season.starts_on} to {season.ends_on}
                  </span>
                  <Button
                    variant="outline"
                    aria-expanded={openId === season.id}
                    onClick={() => setOpenId(openId === season.id ? null : season.id)}
                  >
                    Settings<span className="sr-only"> of {season.name}</span>
                  </Button>
                </div>
                {openId === season.id && (
                  <div className="mb-4 flex flex-col gap-4">
                    <SeasonConfig
                      source={season.source}
                      save={(source) =>
                        saveSetting(season.id, "source", source).then((stored) => stored.source!)
                      }
                    />
                    <PlannedDates
                      dates={season.sync_dates}
                      save={(dates) =>
                        saveSetting(season.id, "dates", { dates }).then(
                          (stored) => stored.sync_dates,
                        )
                      }
                    />
                  </div>
                )}
              </li>
            ))}
          </ul>
        )}
        <form
          onSubmit={submit}
          aria-labelledby="new-season"
          className="flex max-w-sm flex-col gap-4"
        >
          {/* Apart from the settings of the season that may be open above */}
          <h2 id="new-season" className="text-lg font-semibold">
            New season
          </h2>
          {message && <Message>{message}</Message>}
          <FormField label="Half">
            <Select value={half} onChange={(event) => setHalf(event.target.value)}>
              <option value="spring">Spring</option>
              <option value="autumn">Autumn</option>
            </Select>
          </FormField>
          <FormField label="Year">
            <TextInput
              type="number"
              min={2000}
              max={2099}
              required
              value={year}
              onChange={(event) => setYear(event.target.value)}
            />
          </FormField>
          <FormField label="Name">
            <TextInput value={shownName} onChange={(event) => setName(event.target.value)} />
          </FormField>
          {defaults && (
            <p>
              From {defaults.starts_on} to {defaults.ends_on}
            </p>
          )}
          <div>
            <Button type="submit" disabled={waiting}>
              Create season
            </Button>
          </div>
        </form>
      </div>
    </PageLayout>
  );
}
