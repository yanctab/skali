import {
  Badge,
  FormField,
  Message,
  PageLayout,
  Panel,
  Row,
  RowList,
  SectionTitle,
  Select,
  type TilePageProps,
} from "@skali/kit";
import { useEffect, useState } from "react";
import { byDay, clock, day, dayName, lastDay, today, type Game } from "./schedule";

/** The games from today on, day by day. Only `/games` is read: see the tile's README. */
export function GamesPage({ client, moduleId }: TilePageProps) {
  const [games, setGames] = useState<Game[] | null>(null);
  const [failed, setFailed] = useState(false);
  // Empty for every team
  const [team, setTeam] = useState("");

  useEffect(() => {
    client.readModule<{ games: Game[] }>(moduleId, `/games?from=${today()}`).then(
      (answer) => setGames(answer.games),
      () => setFailed(true),
    );
  }, [client, moduleId]);

  // The teams that have a game to show
  const teams = [...new Set(games?.map((game) => game.team))].sort((a, b) =>
    a.localeCompare(b, undefined, { numeric: true }),
  );
  const shown = games?.filter((game) => !team || game.team === team) ?? [];

  return (
    <PageLayout title="Game schedule">
      <div className="flex flex-col gap-6">
        {failed && <Message>The games could not be loaded. Reload the page to try again.</Message>}
        {games?.length === 0 && <p>There are no upcoming games.</p>}
        {teams.length > 0 && (
          <div className="max-w-sm">
            <FormField label="Team">
              <Select value={team} onChange={(event) => setTeam(event.target.value)}>
                <option value="">All teams</option>
                {teams.map((name) => (
                  <option key={name} value={name}>
                    {name}
                  </option>
                ))}
              </Select>
            </FormField>
          </div>
        )}
        {byDay(shown).map(([date, onThatDay]) => (
          <section key={date} className="flex flex-col gap-2">
            <SectionTitle as="h2">{dayName(date)}</SectionTitle>
            <Panel>
              <RowList>
                {onThatDay.map((game) => (
                  <GameRow key={game.id} game={game} />
                ))}
              </RowList>
            </Panel>
          </section>
        ))}
      </div>
    </PageLayout>
  );
}

function GameRow({ game }: { game: Game }) {
  const cancelled = game.status === "cancelled";
  const last = lastDay(game);
  const gathers = !cancelled && game.gathers_at !== game.starts_at;
  return (
    <Row
      struck={cancelled}
      lead={
        game.all_day ? (
          <span className="font-semibold">All day</span>
        ) : (
          <>
            <span className="text-lg font-semibold">{clock(game.starts_at)}</span>
            {/* The end of a later day is told with its day, beside */}
            {last === day(game.starts_at) && (
              <span className="text-sm">
                <span className="sr-only">to </span>
                {clock(game.ends_at)}
              </span>
            )}
          </>
        )
      }
      title={game.home && game.away ? `${game.home} – ${game.away}` : game.title}
      marks={
        <>
          {cancelled && <Badge tone="danger">Cancelled</Badge>}
          <Badge tone="primary">{game.team}</Badge>
          {game.kind === "cup" && <Badge tone="secondary">Cup</Badge>}
        </>
      }
    >
      {last !== day(game.starts_at) && (
        <p>
          Until {dayName(last)}
          {!game.all_day && ` at ${clock(game.ends_at)}`}
        </p>
      )}
      {gathers && <p className="font-semibold text-text">Gather at {clock(game.gathers_at)}</p>}
      {game.venue && <p>{game.venue}</p>}
      {game.series && <p>{game.series}</p>}
    </Row>
  );
}
