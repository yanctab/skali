import { Badge, Button, Panel, Row, RowList, SectionTitle } from "@skali/kit";
import { Lead } from "./Clashes";
import { gameTitle, type CalendarEvent, type Group, type GroupGame } from "./schedule";
import { calendarTexts } from "./texts";

/** Whether the game has a coach to go by, and who is free. */
function verdict({ free, suggested, no_coach }: GroupGame): string[] {
  const t = calendarTexts;
  const names = free.join(", ");
  if (suggested) return [t.suggestedCoach(suggested), t.freeCoaches(names)];
  // Free, but given to another of the games at the same time
  const who = names ? t.freeButTaken(names) : t.noneFree;
  return [no_coach ? t.noCoachCan : t.ownLinkNotCounted, who];
}

interface GameGroupProps {
  event: CalendarEvent;
  group: Group;
  onShow: (game: CalendarEvent) => void;
}

/** Who of the picked coaches can take one game, and what keeps the others. */
export function GameGroup({ event, group, onShow }: GameGroupProps) {
  const game = group.games.find(({ id }) => id === event.id);
  if (!game) return null;
  const [first, second] = verdict(game);
  return (
    <section className="flex flex-col gap-2">
      <SectionTitle as="h3">{calendarTexts.pickedCoaches}</SectionTitle>
      <p className="font-semibold">{first}</p>
      <p>{second}</p>
      {game.busy.length > 0 && (
        <RowList>
          {game.busy.map(({ coach, game: other, hall }) => (
            <Row
              key={coach}
              lead={<Lead game={other} />}
              title={calendarTexts.busyCoach(coach)}
              marks={<Badge>{other.team}</Badge>}
            >
              <p>{gameTitle(other)}</p>
              {other.venue && <p>{other.venue}</p>}
              {hall && <p>{calendarTexts.anotherHall}</p>}
              <div className="pt-1.5">
                <Button variant="secondary" size="sm" onClick={() => onShow(other)}>
                  {calendarTexts.showGame}
                  <span className="sr-only"> {gameTitle(other)}</span>
                </Button>
              </div>
            </Row>
          ))}
        </RowList>
      )}
    </section>
  );
}

/** How many of the games without a coach are listed. */
const LISTED = 12;

interface GamesWithoutCoachProps {
  group: Group;
  onShow: (game: CalendarEvent) => void;
}

/** The games that none of the picked coaches can take, the earliest first. */
export function GamesWithoutCoach({ group, onShow }: GamesWithoutCoachProps) {
  const without = group.games.filter((game) => game.no_coach).slice(0, LISTED);
  return (
    <Panel>
      <div className="flex flex-col gap-4">
        <SectionTitle as="h2">{calendarTexts.gamesWithoutCoach}</SectionTitle>
        {without.length === 0 ? (
          <p>{calendarTexts.allHaveCoach}</p>
        ) : (
          <RowList>
            {without.map((game) => (
              <Row
                key={game.id}
                lead={<Lead game={game} />}
                title={gameTitle(game)}
                clash="no-coach"
                marks={<Badge>{game.team}</Badge>}
                onOpen={() => onShow(game)}
              >
                {game.venue && <p>{game.venue}</p>}
              </Row>
            ))}
          </RowList>
        )}
      </div>
    </Panel>
  );
}
