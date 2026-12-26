import { Badge, Checkbox, Panel, RowList, SectionTitle } from "@skali/kit";
import { clock, dayName } from "../schedule";

/** A home game as the post lists it; an internal game has two teams and no opponent. */
export interface PostRow {
  id: string;
  /** A local time of the club's timezone, shown as written. */
  starts_at: string;
  venue: string;
  opponent: string | null;
  chips: string[];
}

/** What `GET /weekend-post` answers, as far as it is listed here. */
export interface Post {
  days: { date: string; rows: PostRow[] }[];
  left_out: { cancelled: number; all_day: number };
  venues_set: boolean;
}

/** Such as `1 cup game and 2 cancelled games left out`; null when none are. */
function leftOut({ all_day, cancelled }: Post["left_out"]): string | null {
  const counted = (count: number, kind: string) =>
    count > 0 ? [`${count} ${kind} ${count === 1 ? "game" : "games"}`] : [];
  // The all-day games are the cup blocks
  const parts = [...counted(all_day, "cup"), ...counted(cancelled, "cancelled")];
  return parts.length > 0 ? `${parts.join(" and ")} left out` : null;
}

interface PostRowsProps {
  post: Post;
  /** The ids of the rows that are not to be in the post. */
  unticked: ReadonlySet<string>;
  onTick: (id: string, ticked: boolean) => void;
}

/** The home games of the weekend to tick, each as its line in the post: time, team, opponent. */
export function PostRows({ post, unticked, onTick }: PostRowsProps) {
  if (!post.venues_set) {
    return (
      <p>
        No home venues are set yet. An admin adds them on the Weekend post tab of Calendar settings.
      </p>
    );
  }
  const left = leftOut(post.left_out);
  return (
    <>
      {post.days.length === 0 && <p>No home games at our venues this weekend</p>}
      {post.days.map(({ date, rows }) => (
        <section key={date} className="flex flex-col gap-2">
          <SectionTitle as="h2">{dayName(date)}</SectionTitle>
          <Panel>
            <RowList>
              {rows.map((row) => (
                <li key={row.id} className="py-3 first:pt-0 last:pb-0">
                  <Checkbox
                    checked={!unticked.has(row.id)}
                    onChange={(event) => onTick(row.id, event.target.checked)}
                    label={
                      <span className="flex flex-col gap-1">
                        <span className="flex flex-wrap items-center gap-2">
                          <span className="font-semibold tabular-nums">{clock(row.starts_at)}</span>
                          {/* A home match of the feed can be of no team */}
                          {row.chips[0] && <Badge tone="primary">{row.chips[0]}</Badge>}
                          {row.chips[0] && (row.chips[1] || row.opponent) && <span>–</span>}
                          {row.chips[1] ? (
                            <Badge tone="primary">{row.chips[1]}</Badge>
                          ) : (
                            row.opponent && <span>{row.opponent}</span>
                          )}
                        </span>
                        <span className="text-sm text-muted">{row.venue}</span>
                      </span>
                    }
                  />
                </li>
              ))}
            </RowList>
          </Panel>
        </section>
      ))}
      {left && <p className="text-muted">{left}</p>}
    </>
  );
}
