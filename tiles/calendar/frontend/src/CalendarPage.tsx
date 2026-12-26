import { Message, PageLayout, Panel, Summary, type TilePageProps } from "@skali/kit";
import { useCallback, useEffect, useRef, useState } from "react";
import { EventList } from "./EventList";
import { FilterControls } from "./FilterControls";
import { eventsPath, noFilter, startDay, type Filter, type Kind, type Season } from "./query";
import { today, type CalendarEvent } from "./schedule";

/** What tells the calendar pages of the tiles apart. */
export interface Preset {
  title: string;
  /** What the routes of the tile's seasons and teams start with, under the module. */
  prefix: string;
  /** The route that reads the tile's list. */
  list: string;
  /** What the list is of, and the name the route answers it under. */
  noun: "events" | "games";
  /** The only kinds the tile lists; every kind without it. */
  kinds?: Kind[];
}

/** A page of the list, under the preset's noun. */
type Answer = Partial<Record<Preset["noun"], CalendarEvent[]>> & { more: boolean };

interface Listed {
  /** The filter it was read with, and the day its pages go from. */
  filter: Filter;
  start: string;
  /** Before today, as far back as it has been asked for. */
  before: CalendarEvent[];
  /** From today on. */
  ahead: CalendarEvent[];
  earlier: boolean;
  more: boolean;
}

/** The calendar of one tile. */
export function Calendar({ client, moduleId, preset }: TilePageProps & { preset: Preset }) {
  const [listed, setListed] = useState<Listed | null>(null);
  const [failed, setFailed] = useState(false);
  const [filter, setFilter] = useState(noFilter);
  const [teams, setTeams] = useState<string[]>([]);
  const [seasons, setSeasons] = useState<Season[]>([]);
  // Counts the lists asked for, so that an answer for an earlier one is dropped
  const list = useRef(0);
  const loading = useRef(false);

  const read = useCallback(
    async (filter: Filter, start: string, earlier: boolean, offset: number) => {
      const path = eventsPath(preset.list, start, { earlier, offset }, filter);
      const answer = await client.readModule<Answer>(moduleId, path);
      return { events: answer[preset.noun] ?? [], more: answer.more };
    },
    [client, moduleId, preset.list, preset.noun],
  );

  // What there is to filter by. Without it the list is still of use
  useEffect(() => {
    client.readModule<{ teams: string[] }>(moduleId, `${preset.prefix}/teams`).then(
      ({ teams }) =>
        setTeams([...teams].sort((a, b) => a.localeCompare(b, undefined, { numeric: true }))),
      () => setFailed(true),
    );
    client.readModule<{ seasons: Season[] }>(moduleId, `${preset.prefix}/seasons`).then(
      ({ seasons }) => setSeasons(seasons),
      () => setFailed(true),
    );
  }, [client, moduleId, preset.prefix]);

  // As a text, so that the list is not read again when the seasons arrive
  const start = startDay(filter.season, seasons, today());

  useEffect(() => {
    const asked = ++list.current;
    loading.current = false;
    setFailed(false);
    read(filter, start, false, 0).then(
      ({ events, more }) => {
        if (asked !== list.current) return;
        // A season that is over starts at its first day: nothing is before
        const earlier = start === today();
        setListed({ filter, start, before: [], ahead: events, earlier, more });
      },
      () => {
        if (asked === list.current) setFailed(true);
      },
    );
  }, [read, filter, start]);

  /** Reads one more page, at one end of the list. */
  function load(earlier: boolean) {
    if (!listed || loading.current) return;
    loading.current = true;
    const asked = list.current;
    setFailed(false);
    const shown = earlier ? listed.before : listed.ahead;
    read(listed.filter, listed.start, earlier, shown.length)
      .then(
        ({ events, more }) => {
          if (asked !== list.current) return;
          setListed(
            (now) =>
              now &&
              (earlier
                ? { ...now, before: [...events, ...now.before], earlier: more }
                : { ...now, ahead: [...now.ahead, ...events], more }),
          );
        },
        () => {
          if (asked === list.current) setFailed(true);
        },
      )
      .finally(() => {
        if (asked === list.current) loading.current = false;
      });
  }

  const events = listed ? [...listed.before, ...listed.ahead] : [];
  const filtered = JSON.stringify(listed?.filter) !== JSON.stringify(noFilter);

  return (
    <PageLayout title={preset.title}>
      <div className="flex flex-col gap-6">
        {failed && (
          <Message>The {preset.noun} could not be loaded. Reload the page to try again.</Message>
        )}
        <Panel>
          <details>
            <Summary>Filters</Summary>
            <div className="pt-4">
              <FilterControls
                filter={filter}
                teams={teams}
                seasons={seasons}
                kinds={preset.kinds}
                onChange={setFilter}
              />
            </div>
          </details>
        </Panel>
        {listed && events.length === 0 && (
          <p>
            {filtered
              ? `No ${preset.noun} match the filters.`
              : `There are no upcoming ${preset.noun}.`}
          </p>
        )}
        {listed && (
          <EventList
            events={events}
            noun={preset.noun}
            earlier={listed.earlier}
            more={listed.more}
            onEarlier={() => load(true)}
            onMore={() => load(false)}
          />
        )}
      </div>
    </PageLayout>
  );
}

const club: Preset = { title: "Club calendar", prefix: "", list: "/events", noun: "events" };

/** `/calendar`: every event of the club. */
export function CalendarPage(props: TilePageProps) {
  return <Calendar {...props} preset={club} />;
}

const schedule: Preset = {
  title: "Game schedule",
  prefix: "/games",
  list: "/games",
  noun: "games",
  kinds: ["match", "cup"],
};

/** `/calendar/games`: the matches and cups. */
export function GameSchedulePage(props: TilePageProps) {
  return <Calendar {...props} preset={schedule} />;
}
