import { Badge, Button, LeadNote, Panel, Row, RowList, SectionTitle, inWords } from "@skali/kit";
import { clock, day, gameTitle, type CalendarEvent, type Clashes } from "./schedule";
import { calendarTexts } from "./texts";

/** The day and the time a row of a game is led by. */
function Lead({ game }: { game: CalendarEvent }) {
  return (
    <>
      {inWords(day(game.starts_at), { day: "numeric", month: "short" })}
      <LeadNote>{game.all_day ? calendarTexts.allDay : clock(game.starts_at)}</LeadNote>
    </>
  );
}

interface GameClashesProps {
  event: CalendarEvent;
  clashes: Clashes;
  onShow: (game: CalendarEvent) => void;
}

/** What one game clashes with, each with the way to the other game. */
export function GameClashes({ event, clashes, onShow }: GameClashesProps) {
  const own = clashes.games.find(({ id }) => id === event.id)?.clashes ?? [];
  const rows = own.flatMap((clash) => {
    const other = clashes.games.find(({ id }) => id === clash.with);
    return other ? [{ clash, other }] : [];
  });
  if (rows.length === 0) return null;
  return (
    <section className="flex flex-col gap-2">
      <SectionTitle as="h3">{calendarTexts.clashes}</SectionTitle>
      <RowList>
        {rows.map(({ clash, other }) => (
          <Row
            key={other.id}
            lead={<Lead game={other} />}
            title={gameTitle(other)}
            clash={clash.mark}
            marks={<Badge>{other.team}</Badge>}
          >
            {other.venue && <p>{other.venue}</p>}
            {clash.coaches.length > 0 && (
              <p>{calendarTexts.sharedCoaches(clash.coaches.join(", "), clash.coaches.length)}</p>
            )}
            <div className="pt-1.5">
              <Button variant="secondary" size="sm" onClick={() => onShow(other)}>
                {calendarTexts.showGame}
                <span className="sr-only"> {gameTitle(other)}</span>
              </Button>
            </div>
          </Row>
        ))}
      </RowList>
    </section>
  );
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
