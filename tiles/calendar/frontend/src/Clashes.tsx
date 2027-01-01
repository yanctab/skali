import {
  Badge,
  Button,
  Figures,
  Hint,
  LeadNote,
  Message,
  Panel,
  Row,
  RowList,
  SectionTitle,
  Summary,
  clashWord,
  focusWhenGone,
  inWords,
  type ClashKind,
} from "@skali/kit";
import { useState, type ReactNode } from "react";
import { clock, day, gameTitle, type CalendarEvent, type Clashes, type Group } from "./schedule";
import { calendarTexts } from "./texts";

/** The day and the time a row of a game is led by. */
export function Lead({ game }: { game: CalendarEvent }) {
  return (
    <>
      {inWords(day(game.starts_at), { day: "numeric", month: "short" })}
      <LeadNote>{game.all_day ? calendarTexts.allDay : clock(game.starts_at)}</LeadNote>
    </>
  );
}

interface ClashCountersProps {
  count: Clashes["count"];
  /** Where two or more coaches are picked. */
  group?: Group;
  onShow: () => void;
}

/**
 * How many games are picked and how many of them clash, on the dark band, with
 * the way to the list of those.
 */
export function ClashCounters({ count, group, onShow }: ClashCountersProps) {
  return (
    <div className="flex flex-wrap items-center gap-4">
      {/* Four counts need more room to stand in a row than two */}
      <div className={`w-full ${group ? "max-w-2xl" : "max-w-md"}`}>
        <Figures
          on="dark"
          figures={[
            { label: calendarTexts.gamesCounted, value: count.games },
            ...(group ? withoutCoach(group) : []),
            { label: calendarTexts.gamesClashing, value: count.clashing },
          ]}
        />
      </div>
      <Button variant="ghost" onClick={onShow}>
        {calendarTexts.clashes}
      </Button>
    </div>
  );
}

/** The group's games without a coach, and how many days they fall on. */
function withoutCoach({ games }: Group) {
  const without = games.filter((game) => game.no_coach);
  const days = new Set(without.map((game) => day(game.starts_at)));
  return [
    { label: calendarTexts.withoutCoach, value: without.length },
    { label: calendarTexts.daysWithoutCoach, value: days.size },
  ];
}

/** A pair is set aside with `PUT`, and that is undone with `DELETE`. */
export type AsideMethod = "PUT" | "DELETE";

/** The setting aside of clashes, where they are read closer. */
export interface Aside {
  /** The other game of the pair whose change is being saved. */
  saving: number | null;
  /** What has just failed. */
  failed: AsideMethod | null;
  /** `button` is the one that was pressed, which the change takes away. */
  change: (method: AsideMethod, one: number, other: number, button?: Element) => void;
}

interface GameClashesProps {
  event: CalendarEvent;
  clashes: Clashes;
  onShow: (game: CalendarEvent) => void;
  aside?: Aside;
}

interface PairRowProps {
  other: CalendarEvent;
  onShow: (game: CalendarEvent) => void;
  mark?: ClashKind;
  children: ReactNode;
  /** The buttons after "Show that game". */
  actions?: ReactNode;
}

/** The other game of a pair, with the way to it. */
function PairRow({ other, onShow, mark, children, actions }: PairRowProps) {
  return (
    <Row
      lead={<Lead game={other} />}
      title={gameTitle(other)}
      clash={mark}
      marks={<Badge>{other.team}</Badge>}
    >
      {children}
      <div className="flex flex-wrap gap-2 pt-1.5">
        <Button variant="secondary" size="sm" onClick={() => onShow(other)}>
          {calendarTexts.showGame}
          <span className="sr-only"> {gameTitle(other)}</span>
        </Button>
        {actions}
      </div>
    </Row>
  );
}

/** The words of a button after its own, for a screen reader. */
const which = (
  words: (mark: string, tight: boolean, game: string) => string,
  mark: ClashKind,
  other: CalendarEvent,
) => <span className="sr-only"> {words(clashWord(mark), mark === "tight", gameTitle(other))}</span>;

/**
 * What one game clashes with, each with the way to the other game, and folded
 * away what is set aside.
 */
export function GameClashes({ event, clashes, onShow, aside }: GameClashesProps) {
  const own = clashes.games.find(({ id }) => id === event.id)?.clashes ?? [];
  const rows = own.flatMap((clash) => {
    const other = clashes.games.find(({ id }) => id === clash.with);
    return other ? [{ clash, other }] : [];
  });
  const setAside = (clashes.set_aside ?? []).flatMap((pair) => {
    const [one, two] = pair.games;
    if (one.id === event.id) return [{ pair, other: two }];
    return two.id === event.id ? [{ pair, other: one }] : [];
  });
  if (rows.length === 0 && setAside.length === 0) return null;
  return (
    <section className="flex flex-col gap-2">
      <SectionTitle as="h3">{calendarTexts.clashes}</SectionTitle>
      {aside && rows.some(({ clash }) => clash.may_set_aside) && (
        <Hint>{calendarTexts.asideHint}</Hint>
      )}
      {aside?.failed && (
        <Message>
          {aside.failed === "PUT" ? calendarTexts.setAsideFailed : calendarTexts.undoAsideFailed}
        </Message>
      )}
      {rows.length === 0 ? (
        <p>{calendarTexts.noClashCounts}</p>
      ) : (
        <RowList>
          {rows.map(({ clash, other }) => (
            <PairRow
              key={other.id}
              other={other}
              onShow={onShow}
              mark={clash.mark}
              actions={
                aside &&
                clash.may_set_aside && (
                  <Button
                    variant="quiet"
                    size="sm"
                    data-set-aside={other.id}
                    aria-disabled={aside.saving === other.id}
                    onClick={(press) =>
                      aside.change("PUT", event.id, other.id, press?.currentTarget)
                    }
                  >
                    {calendarTexts.setAside}
                    {which(calendarTexts.setAsideWhat, clash.mark, other)}
                  </Button>
                )
              }
            >
              {other.venue && <p>{other.venue}</p>}
              {clash.coaches.length > 0 && (
                <p>{calendarTexts.sharedCoaches(clash.coaches.join(", "), clash.coaches.length)}</p>
              )}
            </PairRow>
          ))}
        </RowList>
      )}
      {setAside.length > 0 && (
        <details>
          <Summary>{calendarTexts.asideFold(setAside.length)}</Summary>
          <RowList>
            {setAside.map(({ pair, other }) => {
              const date = inWords(day(pair.at), { day: "numeric", month: "short" });
              return (
                <PairRow
                  key={other.id}
                  other={other}
                  onShow={onShow}
                  actions={
                    aside &&
                    pair.may_undo && (
                      <Button
                        variant="quiet"
                        size="sm"
                        aria-disabled={aside.saving === other.id}
                        onClick={(press) =>
                          aside.change("DELETE", event.id, other.id, press?.currentTarget)
                        }
                      >
                        {calendarTexts.undoAside}
                        {which(calendarTexts.undoAsideWhat, pair.mark, other)}
                      </Button>
                    )
                  }
                >
                  <p>
                    {pair.by
                      ? calendarTexts.asideBy(clashWord(pair.mark), pair.by, date)
                      : calendarTexts.asideByCoach(clashWord(pair.mark), date)}
                  </p>
                </PairRow>
              );
            })}
          </RowList>
        </details>
      )}
    </section>
  );
}

interface ChangingGameClashesProps extends Omit<GameClashesProps, "aside"> {
  /** Saves the change, after which the clashes are read again. */
  onAside?: (method: AsideMethod, one: number, other: number) => Promise<void>;
}

/** [`GameClashes`], with the saving of what is set aside or brought back. */
export function ChangingGameClashes({ onAside, ...props }: ChangingGameClashesProps) {
  const [saving, setSaving] = useState<number | null>(null);
  const [failed, setFailed] = useState<AsideMethod | null>(null);
  if (!onAside) return <GameClashes {...props} />;
  const change: Aside["change"] = (method, one, other, button) => {
    setSaving(other);
    setFailed(null);
    const section = button?.closest("section");
    if (button && section) {
      // Set aside, it goes into the fold; brought back, to its own button
      focusWhenGone(button, () => [
        method === "DELETE" ? section.querySelector(`[data-set-aside="${other}"]`) : null,
        section.querySelector("summary"),
        // An admin who is no coach, of the last one: neither is there
        section.querySelector("button"),
      ]);
    }
    onAside(method, one, other)
      .catch(() => setFailed(method))
      .finally(() => setSaving(null));
  };
  return <GameClashes {...props} aside={{ saving, failed, change }} />;
}

interface NextClashesProps extends Omit<GameClashesProps, "event"> {
  /** The teams picked; none is every team. */
  teams: string[];
}

/**
 * Every coming clash with a game of the picked teams, the earliest first; each
 * opens its first game.
 */
export function NextClashes({ clashes, teams, onShow }: NextClashesProps) {
  const picked = (game: CalendarEvent) => teams.length === 0 || teams.includes(game.team);
  // A clash is told by both its games: the pair is listed once, at the first
  const pairs = clashes.games.flatMap((game, index) =>
    game.clashes.flatMap((clash) => {
      const other = clashes.games.slice(index + 1).find(({ id }) => id === clash.with);
      return other && (picked(game) || picked(other)) ? [{ game, other, mark: clash.mark }] : [];
    }),
  );
  return (
    <Panel>
      <div className="flex flex-col gap-4">
        <SectionTitle as="h2">{calendarTexts.nextClashes}</SectionTitle>
        {pairs.length === 0 ? (
          <p>{calendarTexts.noClashes}</p>
        ) : (
          <RowList>
            {pairs.map(({ game, other, mark }) => (
              <Row
                key={`${game.id}-${other.id}`}
                lead={<Lead game={game} />}
                title={gameTitle(game)}
                clash={mark}
                onOpen={() => onShow(game)}
              >
                <p>{calendarTexts.withGame(gameTitle(other))}</p>
              </Row>
            ))}
          </RowList>
        )}
      </div>
    </Panel>
  );
}
