import { Message, PageLayout, type TilePageProps } from "@skali/kit";
import { useCallback, useEffect, useRef, useState } from "react";
import { EventList } from "./EventList";
import { eventsPath } from "./query";
import { today, type CalendarEvent } from "./schedule";

/** What tells the calendar pages of the tiles apart. */
export interface Preset {
  title: string;
  /** What the tile's read routes start with, under the module. */
  prefix: string;
}

interface Answer {
  events: CalendarEvent[];
  more: boolean;
}

interface Listed {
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
  // Counts the lists asked for, so that an answer for an earlier one is dropped
  const list = useRef(0);
  const loading = useRef(false);

  const read = useCallback(
    (earlier: boolean, offset: number) =>
      client.readModule<Answer>(
        moduleId,
        eventsPath(preset.prefix, today(), { earlier, offset }),
      ),
    [client, moduleId, preset.prefix],
  );

  useEffect(() => {
    const asked = ++list.current;
    setFailed(false);
    read(false, 0).then(
      ({ events, more }) => {
        if (asked === list.current) setListed({ before: [], ahead: events, earlier: true, more });
      },
      () => {
        if (asked === list.current) setFailed(true);
      },
    );
  }, [read]);

  /** Reads one more page, at one end of the list. */
  function load(earlier: boolean) {
    if (!listed || loading.current) return;
    loading.current = true;
    const asked = list.current;
    setFailed(false);
    read(earlier, (earlier ? listed.before : listed.ahead).length)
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
      .finally(() => (loading.current = false));
  }

  const events = listed ? [...listed.before, ...listed.ahead] : [];

  return (
    <PageLayout title={preset.title}>
      <div className="flex flex-col gap-6">
        {failed && <Message>The events could not be loaded. Reload the page to try again.</Message>}
        {listed && events.length === 0 && <p>There are no upcoming events.</p>}
        {listed && (
          <EventList
            events={events}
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

const club: Preset = { title: "Club calendar", prefix: "" };

/** `/calendar`: every event of the club. */
export function CalendarPage(props: TilePageProps) {
  return <Calendar {...props} preset={club} />;
}
