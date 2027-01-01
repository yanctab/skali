import {
  Button,
  ConfirmDialog,
  focusWhenGone,
  Message,
  PageLayout,
  Panel,
  SectionTitle,
  Summary,
  type TilePageProps,
  compareNames,
} from "@skali/kit";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { AskForNewTime } from "./AskForNewTime";
import { CalendarViews } from "./CalendarViews";
import { ClashCounters, NextClashes } from "./Clashes";
import { EventDetails, readDescription, UnsavedQuestion } from "./EventDetails";
import { EventForm } from "./EventForm";
import {
  dayToAdd,
  fieldsOf,
  focusBack,
  newFields,
  readMayEdit,
  refusal,
  type Changes,
  type EventFields,
  type WrittenEvent,
} from "./eventFields";
import { FilterControls, SchedulePicks, TeamPicker } from "./FilterControls";
import { FilterUnsaved } from "./FilterUnsaved";
import { GamesWithoutCoach } from "./Group";
import { OwnLinks } from "./OwnLinks";
import { RequestsOfGame } from "./RequestFacts";
import { noReview, ReviewList } from "./ReviewList";
import { ToAsk } from "./SendRequest";
import {
  clashesList,
  emptyText,
  emptyWeekText,
  eventsPath,
  filtersLabel,
  noFilter,
  nothingPlanned,
  onlyClubEvents,
  periodPath,
  pickedTeams,
  readLinked,
  startDay,
  stillThere,
  type Coach,
  type Filter,
  type Kind,
  type Noun,
  type OwnLink,
  type Season,
} from "./query";
import {
  isOpen,
  mayAsk,
  movedGames,
  requestMarks,
  requestsAsked,
  useRequests,
  useSent,
  withMoved,
} from "./requests";
import { afterReset, reportedSaves, savedCalendar, type Shown } from "./savedFilter";
import {
  clashMarks,
  day,
  dayName,
  readClashes,
  suggestions,
  today,
  type CalendarEvent,
  type Clashes,
  type TeamColours,
} from "./schedule";
import { calendarTexts } from "./texts";
import { period, type View } from "./view";

/** What tells the calendar pages of the tiles apart. */
export interface Preset {
  /**
   * The title and what the page is for, under it: asked for when the page is
   * drawn, in the language then in force.
   */
  heading: () => { title: string; lead: string };
  /** What the routes of the tile's seasons and teams start with, under the module. */
  prefix: string;
  /** The route that reads the tile's list. */
  list: string;
  noun: Noun;
  /** The only kinds the tile lists; every kind without it. */
  kinds?: Kind[];
  /** Set to false where there is no switch for the club events. */
  clubSwitch?: boolean;
  /** Set where the teams are picked at the top of the page, not in the filters. */
  teamPicker?: boolean;
  /** Where nothing is read before a team is picked. */
  needsTeam?: boolean;
  /** Set where the games that clash are marked. */
  clashes?: boolean;
  /** The view the page opens in. */
  view: View;
}

/** A page of the list, under the preset's noun. */
type Answer = Partial<Record<Noun, CalendarEvent[]>> & { more: boolean };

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

/**
 * The names a tile's teams can be picked from, in the order a reader counts,
 * and each one's colour.
 */
export async function readTeams(
  client: TilePageProps["client"],
  moduleId: string,
  prefix: string,
): Promise<{ teams: string[]; colours: TeamColours }> {
  const read = await client.readModule<{ teams: string[]; colours?: TeamColours }>(
    moduleId,
    `${prefix}/teams`,
  );
  return { teams: [...read.teams].sort(compareNames), colours: read.colours ?? {} };
}

function readSeasons(
  client: TilePageProps["client"],
  moduleId: string,
  prefix: string,
): Promise<Season[]> {
  const path = `${prefix}/seasons`;
  return client.readModule<{ seasons: Season[] }>(moduleId, path).then(({ seasons }) => seasons);
}

function readCoaches(client: TilePageProps["client"], moduleId: string): Promise<Coach[]> {
  return client
    .readModule<{ coaches: Coach[] }>(moduleId, "/games/coaches")
    .then(({ coaches }) => coaches);
}

/**
 * What a page opens with: the calendar's timezone, the lists there are to pick
 * from, and what was saved without what is no longer in them.
 */
export async function openCalendar(
  client: TilePageProps["client"],
  moduleId: string,
  prefix: string,
  saved: Pick<ReturnType<typeof savedCalendar>, "read">,
  /** Set where coaches are picked. */
  withCoaches = false,
) {
  // Without one of them the rest of the page is still of use
  const [shown, named, seasons, timezone, coaches] = await Promise.all([
    saved.read().catch(() => null),
    readTeams(client, moduleId, prefix).catch(() => null),
    readSeasons(client, moduleId, prefix).catch(() => null),
    client.readModule<{ timezone: string }>(moduleId, `${prefix}/timezone`).then(
      ({ timezone }) => timezone,
      // The page then goes by the reader's day
      () => undefined,
    ),
    withCoaches ? readCoaches(client, moduleId).catch(() => null) : null,
  ]);
  const teams = named?.teams ?? null;
  return {
    colours: named?.colours ?? {},
    shown: shown && { ...shown, filter: stillThere(shown.filter, teams, seasons, coaches) },
    teams,
    coaches: coaches ?? [],
    seasons,
    timezone,
    failed: teams === null || seasons === null || (withCoaches && coaches === null),
  };
}

/** The calendar of one tile. */
export function Calendar({ client, moduleId, tileId, preset }: TilePageProps & { preset: Preset }) {
  const [listed, setListed] = useState<Listed | null>(null);
  const [failed, setFailed] = useState(false);
  const [filter, setFilter] = useState(noFilter);
  // Null until they are read
  const [teams, setTeams] = useState<string[] | null>(null);
  const [seasons, setSeasons] = useState<Season[]>([]);
  const [colours, setColours] = useState<TeamColours>({});
  const [coaches, setCoaches] = useState<Coach[]>([]);
  // Counts the lists asked for, so that an answer for an earlier one is dropped
  const list = useRef(0);
  const loading = useRef(false);
  const [view, setView] = useState(preset.view);
  const saved = useMemo(
    () => savedCalendar(client, moduleId, tileId, preset.prefix),
    [client, moduleId, tileId, preset.prefix],
  );
  // Set when the filter or the view could not be saved
  const [filterUnsaved, setFilterUnsaved] = useState(false);
  const saves = useMemo(() => reportedSaves(saved, setFilterUnsaved), [saved]);
  // The calendar's, which says what day today is
  const [timezone, setTimezone] = useState<string>();
  // Set when there is nothing, or not all, to filter by
  const [unlisted, setUnlisted] = useState(false);
  // Nothing of the events is read until it is known what was saved
  const [restored, setRestored] = useState(false);
  // The day that was gone to, in the views of a period; where the list starts until one is
  const [picked, setPicked] = useState<string | null>(null);
  // What was last read of a period, with the path it was read from
  const [inPeriod, setRead] = useState<{ path: string; events: CalendarEvent[] } | null>(null);

  // Whether the reader may add, edit and delete events
  const [editor, setEditor] = useState(false);
  // The event being written; null for a new one. It is written on the page, or
  // in the pane of the details it was opened from
  const [form, setForm] = useState<{
    event: CalendarEvent | null;
    fields: EventFields;
    asked: number;
    inPane: boolean;
  } | null>(null);
  // Whether the form in the pane has something that closing it would lose, and
  // whether it is being asked about
  const typed = useRef(false);
  const takeUnsaved = useCallback((unsaved: boolean) => {
    typed.current = unsaved;
  }, []);
  const [discarding, setDiscarding] = useState(false);
  const [deleting, setDeleting] = useState<CalendarEvent | null>(null);
  // The events whose delete is under way, or done: their Delete takes no press
  const [removing, setRemoving] = useState<ReadonlySet<number>>(new Set());
  // What had the focus when the delete was asked for
  const deleteFrom = useRef<HTMLElement | null>(null);
  const addButton = useRef<HTMLButtonElement>(null);
  // Where the focus is to wait for a delete that has been confirmed
  const waitAt = useRef<HTMLElement | null>(null);
  // The event whose details are shown
  const [details, setDetails] = useState<CalendarEvent | null>(null);
  // Set when it was asked for from the details of another
  const [focusFacts, setFocusFacts] = useState(false);
  // Null until they are read, and on a page that marks none
  const [clashes, setClashes] = useState<Clashes | null>(null);
  const [unchecked, setUnchecked] = useState(false);
  // Set when the own links could not be saved
  const [linksUnsaved, setLinksUnsaved] = useState(false);
  // The details a delete was asked from, which come back if it is cancelled,
  // and whether the focus then goes to their Delete
  const [askedFrom, setAskedFrom] = useState<CalendarEvent | null>(null);
  const [backToDelete, setBackToDelete] = useState(false);
  // Set when the form in the pane has closed: the focus goes back to Edit
  const [backToEdit, setBackToEdit] = useState(false);
  // Set when a delete is cancelled: the details open again once the question is gone
  const [reopen, setReopen] = useState<CalendarEvent | null>(null);
  // What opened the details, which has the focus back when they close
  const opener = useRef<HTMLElement | null>(null);
  // What went wrong with a change that has no form to say it in
  const [refused, setRefused] = useState<string | null>(null);
  // Counts the changes made here, so that everything is read again after one
  const [changed, setChanged] = useState(0);
  // Counts the forms opened, so that each starts anew
  const opened = useRef(0);
  // What opened the form, which has the focus again when it closes
  const [back] = useState(focusBack);
  // What the reader may ask a new time for: of the game schedule only
  const requests = useRequests(client, moduleId, preset.clashes === true, changed);
  // The sent requests, which a visitor sees the accepted ones of
  const { sent, unread } = useSent(client, moduleId, preset.clashes === true, changed);
  // The handler's boxes, which are not saved
  const [review, setReview] = useState(noReview);
  const reviewing = sent?.handles === true && (review.toReview || review.removed);

  // A manual game is moved as it is accepted: the open details follow it
  useEffect(() => {
    setDetails((now) => {
      const fresh = sent?.requests.find(({ game }) => game.id === now?.id)?.game;
      return now && fresh && fresh.starts_at !== now.starts_at ? fresh : now;
    });
  }, [sent]);

  useEffect(() => {
    readMayEdit(client, moduleId, preset.prefix).then(
      setEditor,
      // Without it the page is for reading only
      () => {},
    );
  }, [client, moduleId, preset.prefix]);

  const description = useCallback(
    (id: number) => readDescription(client, moduleId, preset.prefix, id),
    [client, moduleId, preset.prefix],
  );

  const read = useCallback(
    async (filter: Filter, start: string, earlier: boolean, offset: number) => {
      const path = eventsPath(preset.list, start, { earlier, offset }, filter);
      const answer = await readLinked<Answer>(client, moduleId, path, filter.links);
      return { events: answer[preset.noun] ?? [], more: answer.more };
    },
    [client, moduleId, preset.list, preset.noun],
  );

  useEffect(() => {
    let wanted = true;
    openCalendar(client, moduleId, preset.prefix, saved, preset.clashes).then((opened) => {
      if (!wanted) return;
      if (opened.shown) {
        setFilter(opened.shown.filter);
        setView(opened.shown.view);
      }
      setTeams(opened.teams);
      setColours(opened.colours);
      setCoaches(opened.coaches);
      setSeasons(opened.seasons ?? []);
      setUnlisted(opened.failed);
      setTimezone(opened.timezone);
      // The link of a mail about a request asks for the requests, in a list
      if (preset.clashes && requestsAsked(window.location.search)) {
        setFilter((now) => ({ ...now, requests: true }));
        setView("list");
      }
      setRestored(true);
    });
    return () => {
      wanted = false;
    };
  }, [client, moduleId, preset.prefix, preset.clashes, saved]);

  useEffect(() => {
    if (!preset.clashes || !restored) return;
    let wanted = true;
    setUnchecked(false);
    readClashes(client, moduleId, filter).then(
      (read) => {
        if (wanted) setClashes(read);
      },
      () => {
        if (!wanted) return;
        // Marks that are out of date would say what may no longer be so
        setClashes(null);
        setUnchecked(true);
      },
    );
    return () => {
      wanted = false;
    };
  }, [client, moduleId, preset.clashes, restored, filter, changed]);

  // A change made here can bring a team or a season, or take one away
  useEffect(() => {
    if (changed === 0) return;
    const unread = () => setUnlisted(true);
    readTeams(client, moduleId, preset.prefix).then((read) => {
      setTeams(read.teams);
      setColours(read.colours);
    }, unread);
    readSeasons(client, moduleId, preset.prefix).then(setSeasons, unread);
    if (preset.clashes) readCoaches(client, moduleId).then(setCoaches, unread);
  }, [client, moduleId, preset.prefix, preset.clashes, changed]);

  // As a text, so that the list is not read again when the seasons arrive
  const now = today(timezone);
  const start = startDay(filter.season, seasons, now);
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
        const earlier = start === now;
        setListed({ filter, start, before: [], ahead: events, earlier, more });
      },
      () => {
        if (asked === list.current) setFailed(true);
      },
    );
  }, [read, filter, start, now, waiting, restored, changed]);

  const date = picked ?? start;
  const path =
    !restored || view === "list" || waiting
      ? null
      : periodPath(preset.list, period(view, date), filter);

  useEffect(() => {
    if (!path) return;
    let wanted = true;
    setFailed(false);
    readLinked<Answer>(client, moduleId, path, filter.links).then(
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
  }, [client, moduleId, preset.noun, path, filter.links, changed]);

  /** A save that fails leaves what is shown as it is, and the page says so. */
  function save(shown: Shown | null) {
    void saves.save(shown);
  }

  /** A change of the season goes to where that season's list starts. */
  function change(changed: Filter) {
    if (changed.season !== filter.season) setPicked(null);
    setFilter(changed);
    save({ filter: changed, view });
  }

  /**
   * A change of the own links. The marks of a logged-in reader go by those on
   * the server, so everything is read again once they are there, and a picked
   * coach who was only a link is dropped.
   */
  function changeLinks(links: OwnLink[]) {
    const next = { ...filter, links };
    setFilter(next);
    // The links have words of their own for a save that fails
    void saves.save({ filter: next, view }, true).then((kept) => {
      // The marks of a logged-in reader would leave the new links out
      setLinksUnsaved(!kept);
      if (!kept) return;
      setChanged((count) => count + 1);
      readCoaches(client, moduleId).then(
        (coaches) =>
          setFilter((now) => {
            const kept = stillThere(now, null, null, coaches);
            // The same object where nothing is dropped, so that nothing is read again
            return kept.coaches.length === now.coaches.length ? now : kept;
          }),
        () => setUnlisted(true),
      );
    });
  }

  function changeView(changed: View) {
    setView(changed);
    save({ filter, view: changed });
  }

  function showClashes() {
    const shown = clashesList(filter);
    setFilter(shown.filter);
    setView(shown.view);
    save(shown);
  }

  /** Back to how the page opens the first time, but for the own links. */
  function reset() {
    setPicked(null);
    setReview(noReview);
    const left = afterReset(filter, preset.view);
    setFilter(left.filter);
    setView(preset.view);
    save(left.saved);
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

  function open(event: CalendarEvent | null, fields: EventFields, inPane = false) {
    setRefused(null);
    if (!inPane) back.keep(document.activeElement as HTMLElement | null);
    setForm({ event, fields, asked: ++opened.current, inPane });
  }

  const changes: Changes = {
    onAdd(day, time) {
      open(null, newFields({ preset, date: day, time, filter }));
    },
    onEdit({ id }) {
      // Read for its description, which no list has
      client.readModule<WrittenEvent>(moduleId, `/events/${id}`).then(
        (event) => open(event, fieldsOf(event)),
        (error) => setRefused(refusal(error)),
      );
    },
    onDelete(event) {
      setRefused(null);
      deleteFrom.current = document.activeElement as HTMLElement | null;
      setDeleting(event);
    },
    async onMark({ id }, game) {
      setRefused(null);
      try {
        const path = `/events/${id}`;
        // No answer takes the mark back
        const marked = await (game === null
          ? client.postModule<CalendarEvent>(moduleId, `${path}/unmark`, {})
          : client.putModule<CalendarEvent>(moduleId, `${path}/game`, { game }));
        // The pressed button is gone, and had the focus
        setFocusFacts(true);
        setDetails((now) => (now?.id === id ? marked : now));
      } catch (error) {
        // The message is on the page, under the details
        closeDetails();
        setRefused(refusal(error));
      }
      setChanged((count) => count + 1);
    },
    removing,
  };

  // The form opens in the pane. A delete closes the details first, and the
  // focus is back on the event they were of
  const fromDetails: Changes = {
    ...changes,
    onEdit({ id }) {
      setBackToEdit(false);
      client.readModule<WrittenEvent>(moduleId, `/events/${id}`).then(
        (event) => open(event, fieldsOf(event), true),
        (error) => {
          closeDetails();
          setRefused(refusal(error));
        },
      );
    },
    onDelete(event) {
      closeDetails();
      setAskedFrom(event);
      changes.onDelete(event);
    },
  };

  /** A form that was open in the pane goes with it. */
  function dropPaneForm() {
    setForm((now) => (now?.inPane ? null : now));
  }

  /** Opens the details of an event, with the focus where a dialog puts it. */
  function openDetails(event: CalendarEvent) {
    opener.current = document.activeElement as HTMLElement | null;
    dropPaneForm();
    setBackToDelete(false);
    setBackToEdit(false);
    setFocusFacts(false);
    setDetails(event);
  }

  /** The other game of a clash takes the place of the one that is open. */
  function showGame(game: CalendarEvent) {
    dropPaneForm();
    setBackToDelete(false);
    setBackToEdit(false);
    setFocusFacts(true);
    setDetails(game);
  }

  function closeDetails() {
    dropPaneForm();
    setDetails(null);
  }

  /** The pane asks before it closes on something typed. */
  function holds() {
    if (!typed.current) return false;
    setDiscarding(true);
    return true;
  }

  /** A delete that is not done: the details it was asked from come back. */
  function keep() {
    setDeleting(null);
    setReopen(askedFrom);
    setAskedFrom(null);
  }

  useEffect(() => {
    if (!reopen) return;
    // The question has given the focus away: what opened the details takes it
    // first, so that the details give it back there when they close
    if (opener.current?.isConnected) opener.current.focus();
    setBackToDelete(true);
    setBackToEdit(false);
    setDetails(reopen);
    setReopen(null);
  }, [reopen]);

  /** Closes the form and reads everything again, with the change in it. */
  function done() {
    setForm(null);
    setChanged((count) => count + 1);
  }

  function remove({ id }: CalendarEvent) {
    // The event's place is its Delete in the list. Without one on the page, it
    // is what the delete was asked from, or what opened the details
    waitAt.current =
      document.querySelector<HTMLElement>(`[data-delete="${id}"]`) ??
      (askedFrom ? opener.current : deleteFrom.current);
    setDeleting(null);
    setAskedFrom(null);
    setRemoving((ids) => new Set(ids).add(id));
    client.writeModule(moduleId, "DELETE", `/events/${id}`).then(done, (error) => {
      setRemoving((ids) => new Set([...ids].filter((other) => other !== id)));
      setRefused(refusal(error));
    });
  }

  // Once the question is gone, which gives the focus back to what had it
  useEffect(() => {
    const from = waitAt.current;
    if (deleting || !from) return;
    waitAt.current = null;
    // Lost where the details, and their Delete with them, closed at the question
    if (document.activeElement === document.body) from.focus();
    keepPlace(from, () => addButton.current);
  }, [deleting]);

  const words = wordsOf(preset.noun);
  // Of the event whose details are open only: its read can come back late
  const inPane = form?.inPane && details && form.event?.id === details.id ? form : null;
  const { title, lead } = preset.heading();
  const events = listed ? [...listed.before, ...listed.ahead] : [];
  // What the view shows, and the filter it was read with
  const shown =
    view === "list"
      ? listed && events
      : inPeriod && inPeriod.path === path
        ? inPeriod.events
        : null;
  const shownFilter = (view === "list" && listed?.filter) || filter;
  const seasonShown = seasons.find(({ name }) => name === shownFilter.season);
  // An accepted game has an outline at its new time, among what is listed
  const outlines = movedGames(sent?.requests ?? []).filter(
    (outline) =>
      (shownFilter.kinds.length === 0 || shownFilter.kinds.includes(outline.kind)) &&
      (shownFilter.origins.length === 0 || shownFilter.origins.includes(outline.origin)) &&
      (!seasonShown ||
        (day(outline.starts_at) >= seasonShown.starts_on &&
          day(outline.starts_at) <= seasonShown.ends_on)) &&
      // Under the other boxes, only that of a game that is listed
      (!(shownFilter.clashes || shownFilter.otherHalls) ||
        shownFilter.requests ||
        shown?.some(({ id }) => id === outline.moved!.id)),
  );
  // As far as the list is read: from its first day, and to its last with more
  const first = listed?.before[0];
  const last = listed?.ahead[listed.ahead.length - 1];
  const days =
    view !== "list"
      ? period(view, date)
      : {
          from: first ? day(first.starts_at) : (listed?.start ?? start),
          to: listed?.more && last ? day(last.starts_at) : undefined,
        };
  const teamsShown = pickedTeams(shownFilter, coaches);
  // In the list, what is ahead is what is planned, and only when all of it is read
  const teamHasNothing =
    shown !== null &&
    onlyClubEvents(shownFilter, {
      events: shown,
      ahead: view === "list" ? (listed?.ahead ?? []) : shown,
      more: view === "list" && listed !== null && listed.more,
    });

  return (
    <PageLayout
      title={title}
      lead={lead}
      foot={
        clashes && (
          <ClashCounters count={clashes.count} group={clashes.group} onShow={showClashes} />
        )
      }
      actions={
        editor && (
          <Button
            ref={addButton}
            variant="accent"
            onClick={() => changes.onAdd(dayToAdd(view, start, date))}
          >
            {words.add}
          </Button>
        )
      }
    >
      <EventDetails
        event={details}
        read={description}
        changes={editor ? fromDetails : undefined}
        focusDelete={backToDelete}
        focusEdit={backToEdit}
        colours={colours}
        clashes={clashes}
        onShow={showGame}
        onAside={(method, one, other) =>
          client
            .writeModule(moduleId, method, `/games/set-aside/${one}/${other}`)
            // Read again after a refusal too: the pair may not clash any more
            .finally(() => setChanged((count) => count + 1))
        }
        focusFacts={focusFacts}
        asking={(event) => {
          const ofGame = sent?.requests.filter(({ games }) => games.includes(event.id)) ?? [];
          return (
            preset.clashes && (
              <>
                <RequestsOfGame
                  client={client}
                  moduleId={moduleId}
                  requests={ofGame}
                  handles={sent?.handles ?? false}
                  onChanged={() => setChanged((count) => count + 1)}
                />
                {/* One open request to a game */}
                {mayAsk(requests.mine, event, new Date()) && !ofGame.some(isOpen) && (
                  <AskForNewTime
                    client={client}
                    moduleId={moduleId}
                    game={event}
                    draft={requests.mine?.drafts.find(({ game }) => game.id === event.id)}
                    timezone={timezone}
                    onDraft={requests.reload}
                  />
                )}
              </>
            )
          );
        }}
        aside={
          clashes &&
          (clashes.group ? (
            <GamesWithoutCoach group={clashes.group} onShow={openDetails} />
          ) : (
            <NextClashes
              clashes={clashes}
              teams={pickedTeams(filter, coaches)}
              onShow={openDetails}
            />
          ))
        }
        editing={
          inPane && {
            title: words.edit,
            form: (
              <EventForm
                key={inPane.asked}
                initial={inPane.fields}
                kinds={preset.kinds}
                teams={teams ?? []}
                submit={words.save}
                save={async (written) => {
                  const path = `/events/${details!.id}`;
                  const saved = await client.putModule<CalendarEvent>(moduleId, path, written);
                  done();
                  setBackToEdit(true);
                  // Not opened again if it was closed while it was saved
                  setDetails((now) => (now?.id === saved.id ? saved : now));
                }}
                cancel={() => {
                  setForm(null);
                  setBackToDelete(false);
                  setBackToEdit(true);
                }}
                remove={() => fromDetails.onDelete(details!)}
                onUnsaved={takeUnsaved}
              />
            ),
          }
        }
        onClose={closeDetails}
        holds={holds}
      >
        {/* No change is taken before the saved filter is in place: it would be lost */}
        <div className="flex flex-col gap-6" inert={!restored}>
          {form && !form.inPane && (
            <Panel>
              <div className="flex flex-col gap-4">
                <SectionTitle as="h2">{form.event ? words.edit : words.new}</SectionTitle>
                <EventForm
                  key={form.asked}
                  initial={form.fields}
                  kinds={preset.kinds}
                  teams={teams ?? []}
                  submit={form.event ? words.save : words.add}
                  save={async (event) => {
                    const [method, path] = form.event
                      ? (["PUT", `/events/${form.event.id}`] as const)
                      : (["POST", "/events"] as const);
                    await client.writeModule(moduleId, method, path, event);
                    done();
                    back.give();
                  }}
                  cancel={() => {
                    setForm(null);
                    back.give();
                  }}
                  remove={form.event ? () => changes.onDelete(form.event!) : undefined}
                  removing={form.event ? removing.has(form.event.id) : false}
                />
              </div>
            </Panel>
          )}
          <Panel>
            {/* A club without teams has none to pick from, and lists its events */}
            {preset.teamPicker && (preset.needsTeam || teams?.length !== 0) && (
              <div className="mb-4">
                <TeamPicker
                  all={!preset.needsTeam}
                  colours={colours}
                  teams={teams}
                  picked={filter.teams}
                  onPick={(teams) => change({ ...filter, teams })}
                />
              </div>
            )}
            {preset.clashes && (
              <div className="mb-4 flex flex-col gap-3">
                <SchedulePicks
                  filter={filter}
                  coaches={coaches}
                  showRequests={
                    filter.requests ||
                    sent?.handles ||
                    sent?.requests.some(({ details }) => details)
                  }
                  review={sent?.handles ? review : undefined}
                  onReview={setReview}
                  onChange={change}
                />
                <OwnLinks
                  coaches={coaches.map(({ name }) => name)}
                  teams={teams ?? []}
                  links={filter.links}
                  unsaved={linksUnsaved}
                  onChange={changeLinks}
                />
              </div>
            )}
            <details>
              <Summary>{filtersLabel(filter, preset)}</Summary>
              <div className="flex flex-col items-start gap-5 pt-4">
                <FilterControls
                  filter={filter}
                  // A picker of its own stands above
                  teams={preset.teamPicker ? [] : (teams ?? [])}
                  colours={colours}
                  seasons={seasons}
                  kinds={preset.kinds}
                  clubSwitch={preset.clubSwitch}
                  onChange={change}
                />
                <Button variant="secondary" size="sm" onClick={reset}>
                  {calendarTexts.reset}
                </Button>
              </div>
            </details>
          </Panel>
          {/* Nothing stands above the first panel, where the band is */}
          <FilterUnsaved unsaved={filterUnsaved} onRetry={() => save({ filter, view })} />
          {(failed || unlisted) && <Message>{words.unread}</Message>}
          {refused && <Message>{refused}</Message>}
          {unchecked && <Message>{calendarTexts.clashesUnread}</Message>}
          {requests.unread && <Message>{calendarTexts.requestsUnread}</Message>}
          {unread && <Message>{calendarTexts.sentUnread}</Message>}
          {requests.mine && (
            <ToAsk
              client={client}
              moduleId={moduleId}
              drafts={requests.mine.drafts}
              onOpen={openDetails}
              onChanged={requests.reload}
            />
          )}
          {deleting && (
            <ConfirmDialog
              destructive
              confirmLabel={words.delete}
              onConfirm={() => remove(deleting)}
              onCancel={keep}
            >
              {calendarTexts.askDelete(deleting.title, dayName(day(deleting.starts_at)))}
            </ConfirmDialog>
          )}
          {/* While a box of the handler's is ticked, its list stands in place of the games */}
          {reviewing ? (
            <ReviewList
              client={client}
              moduleId={moduleId}
              requests={sent.requests}
              show={review}
              onChanged={() => setChanged((count) => count + 1)}
              onOpen={openDetails}
            />
          ) : (
            <>
              {waiting && <p>{calendarTexts.pickTeamAbove}</p>}
              {view === "list" && listed && events.length === 0 && (
                <p>{emptyText(preset.noun, listed.filter, preset)}</p>
              )}
              {/* The club events are still listed, under it */}
              {teamHasNothing && <p>{nothingPlanned(shownFilter.teams.length)}</p>}
              <CalendarViews
                view={view}
                onView={changeView}
                changes={editor ? changes : undefined}
                onOpen={openDetails}
                date={date}
                onDate={setPicked}
                noun={preset.noun}
                timezone={timezone}
                events={shown && withMoved(shown, outlines, { teams: teamsShown, ...days })}
                requests={sent ? requestMarks(sent.requests) : undefined}
                colours={colours}
                marks={clashes ? clashMarks(clashes) : undefined}
                notes={clashes ? suggestions(clashes) : undefined}
                emptyWeek={emptyWeekText(preset.noun, filter, preset)}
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
            </>
          )}
        </div>
      </EventDetails>
      {/* Outside the calendar, so that its buttons are not what opened the pane */}
      {discarding && inPane && (
        <UnsavedQuestion
          title={details!.title}
          onDiscard={() => {
            setDiscarding(false);
            closeDetails();
          }}
          onKeep={() => setDiscarding(false)}
        />
      )}
    </PageLayout>
  );
}

/**
 * A deleted event's row goes. The focus then goes to the row after it, on
 * whichever day, else the one before, else to what `otherwise` gives.
 */
function keepPlace(from: HTMLElement, otherwise: () => HTMLElement | null) {
  const rows = [...(from.closest("[data-events]")?.querySelectorAll("li") ?? [])];
  const at = rows.indexOf(from.closest("li")!);
  const beside = at < 0 ? [] : [rows[at + 1], rows[at - 1]];
  focusWhenGone(from, () => [...beside, otherwise()]);
}

/** What a page says of its events, or of its games: Swedish inflects the two apart. */
function wordsOf(noun: Noun) {
  const t = calendarTexts;
  return noun === "games"
    ? {
        add: t.addGame,
        new: t.newGame,
        edit: t.editGame,
        save: t.saveGame,
        delete: t.deleteGame,
        unread: t.scheduleUnread,
      }
    : {
        add: t.addEvent,
        new: t.newEvent,
        edit: t.editEvent,
        save: t.saveEvent,
        delete: t.deleteEvent,
        unread: t.eventsUnread,
      };
}

export const clubCalendar: Preset = {
  heading: () => ({ title: calendarTexts.clubTitle, lead: calendarTexts.clubLead }),
  prefix: "",
  list: "/events",
  noun: "events",
  teamPicker: true,
  view: "week",
};

/** `/calendar`: every event of the club. */
export function CalendarPage(props: TilePageProps) {
  return <Calendar {...props} preset={clubCalendar} />;
}

export const teamCalendar: Preset = {
  heading: () => ({ title: calendarTexts.teamTitle, lead: calendarTexts.teamLead }),
  prefix: "/team",
  list: "/team/events",
  noun: "events",
  teamPicker: true,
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
  heading: () => ({ title: calendarTexts.scheduleTitle, lead: calendarTexts.scheduleLead }),
  prefix: "/games",
  list: "/games",
  noun: "games",
  kinds: ["match", "cup"],
  clubSwitch: false,
  clashes: true,
  view: "list",
};

/** `/calendar/games`: the matches and cups. */
export function GameSchedulePage(props: TilePageProps) {
  return <Calendar {...props} preset={schedule} />;
}
