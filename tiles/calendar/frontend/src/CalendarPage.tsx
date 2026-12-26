import { Button, Message, PageLayout, Panel, Summary, type TilePageProps } from "@skali/kit";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { CalendarViews } from "./CalendarViews";
import { FilterControls, TeamPicker } from "./FilterControls";
import {
  eventsPath,
  noFilter,
  periodPath,
  startDay,
  type Filter,
  type Kind,
  type Season,
} from "./query";
import { savedCalendar, type Shown } from "./savedFilter";
import { today, type CalendarEvent } from "./schedule";
import { period, type View } from "./view";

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
  /** Set to false where there is no switch for the club events. */
  clubSwitch?: boolean;
  /** Where nothing is read before a team is picked, in a picker of its own. */
  needsTeam?: boolean;
  /** The view the page opens in. */
  view: View;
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

/** The names a tile's teams can be picked from, in the order a reader counts. */
export async function readTeams(
  client: TilePageProps["client"],
  moduleId: string,
  prefix: string,
): Promise<string[]> {
  const { teams } = await client.readModule<{ teams: string[] }>(moduleId, `${prefix}/teams`);
  return [...teams].sort((a, b) => a.localeCompare(b, undefined, { numeric: true }));
}

/** The calendar of one tile. */
export function Calendar({
  client,
  moduleId,
  tileId,
  preset,
}: TilePageProps & { preset: Preset }) {
  const [listed, setListed] = useState<Listed | null>(null);
  const [failed, setFailed] = useState(false);
  const [filter, setFilter] = useState(noFilter);
  // Null until they are read
  const [teams, setTeams] = useState<string[] | null>(null);
  const [seasons, setSeasons] = useState<Season[]>([]);
  // Counts the lists asked for, so that an answer for an earlier one is dropped
  const list = useRef(0);
  const loading = useRef(false);
  const [view, setView] = useState(preset.view);
  const saved = useMemo(
    () => savedCalendar(client, moduleId, tileId, preset.prefix),
    [client, moduleId, tileId, preset.prefix],
  );
  // Nothing of the events is read until it is known what was saved
  const [restored, setRestored] = useState(false);
  // The day that was gone to, in the views of a period; where the list starts until one is
  const [picked, setPicked] = useState<string | null>(null);
  // What was last read of a period, with the path it was read from
  const [inPeriod, setRead] = useState<{ path: string; events: CalendarEvent[] } | null>(null);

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
    readTeams(client, moduleId, preset.prefix).then(setTeams, () => setFailed(true));
    client.readModule<{ seasons: Season[] }>(moduleId, `${preset.prefix}/seasons`).then(
      ({ seasons }) => setSeasons(seasons),
      () => setFailed(true),
    );
  }, [client, moduleId, preset.prefix]);

  useEffect(() => {
    let wanted = true;
    saved
      .read()
      .then(
        (shown) => {
          if (!wanted || !shown) return;
          setFilter(shown.filter);
          setView(shown.view);
        },
        // Without it the page opens as it does the first time
        () => {},
      )
      .finally(() => {
        if (wanted) setRestored(true);
      });
    return () => {
      wanted = false;
    };
  }, [saved]);

  // As a text, so that the list is not read again when the seasons arrive
  const start = startDay(filter.season, seasons, today());
  const waiting = preset.needsTeam === true && filter.teams.length === 0;

  useEffect(() => {
    if (!restored) return;
    const asked = ++list.current;
    loading.current = false;
    setFailed(false);
    if (waiting) {
      setListed(null);
      return;
    }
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
  }, [read, filter, start, waiting, restored]);

  const date = picked ?? start;
  const path =
    !restored || view === "list" || waiting
      ? null
      : periodPath(preset.list, period(view, date), filter);

  useEffect(() => {
    if (!path) return;
    let wanted = true;
    setFailed(false);
    client.readModule<Answer>(moduleId, path).then(
      (answer) => {
        if (wanted) setRead({ path, events: answer[preset.noun] ?? [] });
      },
      () => {
        if (wanted) setFailed(true);
      },
    );
    return () => {
      wanted = false;
    };
  }, [client, moduleId, preset.noun, path]);

  /** A save that fails leaves the page as it is: the next change saves again. */
  function save(shown: Shown | null) {
    saved.save(shown).catch(() => {});
  }

  /** A change of the season goes to where that season's list starts. */
  function change(changed: Filter) {
    if (changed.season !== filter.season) setPicked(null);
    setFilter(changed);
    save({ filter: changed, view });
  }

  function changeView(changed: View) {
    setView(changed);
    save({ filter, view: changed });
  }

  /** Back to how the page opens the first time, with nothing saved. */
  function reset() {
    setPicked(null);
    setFilter(noFilter);
    setView(preset.view);
    save(null);
  }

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
      {/* No change is taken before the saved filter is in place: it would be lost */}
      <div className="flex flex-col gap-6" inert={!restored}>
        {failed && (
          <Message>The {preset.noun} could not be loaded. Reload the page to try again.</Message>
        )}
        <Panel>
          {preset.needsTeam && (
            <div className="mb-4">
              <TeamPicker
                teams={teams}
                picked={filter.teams}
                onPick={(teams) => change({ ...filter, teams })}
              />
            </div>
          )}
          <details>
            <Summary>Filters</Summary>
            <div className="flex flex-col items-start gap-5 pt-4">
              <FilterControls
                filter={filter}
                // A picker of its own stands above
                teams={preset.needsTeam ? [] : (teams ?? [])}
                seasons={seasons}
                kinds={preset.kinds}
                clubSwitch={preset.clubSwitch}
                onChange={change}
              />
              <Button variant="quiet" size="sm" onClick={reset}>
                Reset
              </Button>
            </div>
          </details>
        </Panel>
        {waiting && <p>Pick a team above to see its events and the club's.</p>}
        {view === "list" && listed && events.length === 0 && (
          <p>
            {filtered
              ? `No ${preset.noun} match the filters.`
              : `There are no upcoming ${preset.noun}.`}
          </p>
        )}
        <CalendarViews
          view={view}
          onView={changeView}
          date={date}
          onDate={setPicked}
          noun={preset.noun}
          events={
            view === "list"
              ? listed && events
              : inPeriod && inPeriod.path === path
                ? inPeriod.events
                : null
          }
          paging={
            listed
              ? {
                  earlier: listed.earlier,
                  more: listed.more,
                  onEarlier: () => load(true),
                  onMore: () => load(false),
                }
              : undefined
          }
        />
      </div>
    </PageLayout>
  );
}

const club: Preset = {
  title: "Club calendar",
  prefix: "",
  list: "/events",
  noun: "events",
  view: "week",
};

/** `/calendar`: every event of the club. */
export function CalendarPage(props: TilePageProps) {
  return <Calendar {...props} preset={club} />;
}

export const teamCalendar: Preset = {
  title: "Team calendar",
  prefix: "/team",
  list: "/team/events",
  noun: "events",
  needsTeam: true,
  // The club events are always in it
  clubSwitch: false,
  view: "week",
};

/** `/calendar/team`: the picked teams' events and the club events. */
export function TeamCalendarPage(props: TilePageProps) {
  return <Calendar {...props} preset={teamCalendar} />;
}

const schedule: Preset = {
  title: "Game schedule",
  prefix: "/games",
  list: "/games",
  noun: "games",
  kinds: ["match", "cup"],
  clubSwitch: false,
  view: "list",
};

/** `/calendar/games`: the matches and cups. */
export function GameSchedulePage(props: TilePageProps) {
  return <Calendar {...props} preset={schedule} />;
}
