import { Badge, Button, Panel, Row, RowList, SectionTitle } from "@skali/kit";
import { Lead } from "./Clashes";
import { gameTitle, type CalendarEvent, type Group, type GroupGame, type Why } from "./schedule";
import { calendarTexts } from "./texts";

/** Who is free, in a line for each thing that keeps them from the game. */
function whoIsFree({ free, taken }: GroupGame): string[] {
  const t = calendarTexts;
  if (free.length === 0) return [t.noneFree];
  const lines: Record<Why, (names: string) => string> = {
    time: t.freeButTaken,
    hall_limit: t.hallTaken,
    tight: t.tightTaken,
    team_halls: t.teamHallsTaken,
  };
  const whyOf = (name: string) => taken.find(({ coach }) => coach === name)?.why;
  return [undefined, ...(Object.keys(lines) as Why[])].flatMap((why) => {
    const names = free.filter((name) => whyOf(name) === why).join(", ");
    return names ? [why ? lines[why](names) : t.freeCoaches(names)] : [];
  });
}

/** Whether the game has a coach to go by, and who is free. */
function verdict(game: GroupGame): string[] {
  const t = calendarTexts;
  const { free, suggested, no_coach } = game;
  if (suggested) return [t.suggestedCoach(suggested), t.freeCoaches(free.join(", "))];
  return [no_coach ? t.noCoachCan : t.ownLinkNotCounted, ...whoIsFree(game)];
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
  const [first, ...rest] = verdict(game);
  const inTheWay = [
    // An overlap is told by its line alone
    ...game.taken
      .filter(({ why }) => why !== "time")
      .map(({ coach, game: other }) => ({
        coach,
        other,
        title: calendarTexts.suggestedCoach(coach),
        hall: false,
      })),
    ...game.busy.map(({ coach, game: other, hall }) => ({
      coach,
      other,
      title: calendarTexts.busyCoach(coach),
      hall,
    })),
  ];
  return (
    <section className="flex flex-col gap-2">
      <SectionTitle as="h3">{calendarTexts.pickedCoaches}</SectionTitle>
      <p className="font-semibold">{first}</p>
      {rest.map((line) => (
        <p key={line}>{line}</p>
      ))}
      {inTheWay.length > 0 && (
        <RowList>
          {inTheWay.map(({ coach, other, title, hall }) => (
            <Row
              key={coach}
              lead={<Lead game={other} />}
              title={title}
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
