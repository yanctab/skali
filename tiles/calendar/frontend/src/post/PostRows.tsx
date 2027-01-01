import {
  Badge,
  Button,
  Checkbox,
  FormField,
  Hint,
  RowList,
  SectionTitle,
  TextInput,
} from "@skali/kit";
import { type FormEvent, useState } from "react";
import { clock, dayName } from "../schedule";
import { calendarTexts } from "../texts";

/**
 * A home game as the post lists it; an internal game has two teams and no
 * opponent. A game without one of our teams has no chips, but `host` at home.
 */
export interface PostRow {
  id: string;
  /** A local time of the club's timezone, shown as written. */
  starts_at: string;
  venue: string;
  host: string | null;
  opponent: string | null;
  chips: string[];
}

/** What `GET /weekend-post` answers, as far as it is listed here. */
export interface Post {
  days: { date: string; rows: PostRow[] }[];
  left_out: { cancelled: number; all_day: number };
  venues_set: boolean;
}

/** The side drawn first, which is our team when we play, and whom it meets. */
export type Side = "home" | "away";

/** Shorter names for this post only, by the id of the row. */
export type ShortNames = Readonly<Record<string, Partial<Record<Side, string>>>>;

const NAME_MOST = 60;

/** The name a side of the row has in the calendar; an internal game has two teams. */
function fullName(row: PostRow, side: Side): string {
  return (side === "home" ? (row.chips[0] ?? row.host) : (row.chips[1] ?? row.opponent)) ?? "";
}

/** The row as it is drawn and written, with its shorter names. */
function renamed(row: PostRow, short: Partial<Record<Side, string>>): PostRow {
  const [home, second] = row.chips;
  const team = home && (short.home ?? home);
  return {
    ...row,
    host: row.host && (short.home ?? row.host),
    chips: second ? [team, short.away ?? second] : team ? [team] : [],
    opponent: row.opponent && (short.away ?? row.opponent),
  };
}

interface NameFieldProps {
  full: string;
  short?: string;
  /** Whether the name is too wide as it is drawn now. */
  refused: boolean;
  /** The shorter name, or null for the full one again. */
  onName: (name: string | null) => void;
}

/** A shorter name for one side of a row, in this post only. */
function NameField({ full, short, refused, onName }: NameFieldProps) {
  const [draft, setDraft] = useState(short ?? full);
  const [long, setLong] = useState(false);

  function use(event: FormEvent) {
    event.preventDefault();
    const name = draft.trim();
    if (name === "" || name === full) {
      setLong(false);
      setDraft(full);
      onName(null);
      return;
    }
    // The server counts characters, not the UTF-16 units of `length`
    const fits = [...name].length <= NAME_MOST;
    setLong(!fits);
    if (fits) onName(name);
  }

  const error = long
    ? calendarTexts.nameTooLong
    : refused
      ? calendarTexts.nameTooWide(short ?? full)
      : undefined;
  return (
    <form onSubmit={use} className="flex flex-col items-start gap-2">
      <div className="self-stretch">
        <FormField
          label={calendarTexts.nameLabel}
          hint={calendarTexts.nameHint(full)}
          error={error}
        >
          <TextInput value={draft} onChange={(event) => setDraft(event.target.value)} />
        </FormField>
      </div>
      <Button type="submit" variant="secondary" size="sm">
        {calendarTexts.useName}
      </Button>
    </form>
  );
}

interface PostRowsProps {
  post: Post;
  /** The ids of the rows that are not to be in the post. */
  unticked: ReadonlySet<string>;
  onTick: (id: string, ticked: boolean) => void;
  names?: ShortNames;
  /** The row and side that are too wide for the picture. */
  refused?: { row: string; side: Side } | null;
  onName: (id: string, side: Side, name: string | null) => void;
}

/** The home games of the weekend to tick, each as its line in the post: time, team, opponent. */
export function PostRows({ post, unticked, onTick, names = {}, refused, onName }: PostRowsProps) {
  if (!post.venues_set) {
    return <p>{calendarTexts.noHomeVenues}</p>;
  }
  const { all_day, cancelled } = post.left_out;
  return (
    <>
      {post.days.length === 0 && <p>{calendarTexts.noGamesThisWeekend}</p>}
      {post.days.map(({ date, rows }) => (
        <section key={date} className="flex flex-col gap-2">
          <SectionTitle as="h3">{dayName(date)}</SectionTitle>
          <RowList>
            {rows.map((row) => {
              const ticked = !unticked.has(row.id);
              const short = names[row.id] ?? {};
              const wide = ticked && refused?.row === row.id ? refused.side : null;
              const drawn = renamed(row, short);
              const dash = Boolean(drawn.chips[1] || drawn.opponent);
              const fields = (["home", "away"] as const).filter(
                (side) => ticked && (side === wide || short[side] !== undefined),
              );
              return (
                <li key={row.id} className="@container py-3 first:pt-0 last:pb-0">
                  <Checkbox
                    checked={ticked}
                    onChange={(event) => onTick(row.id, event.target.checked)}
                    label={
                      // The time in a column of its own, so that what wraps stays beside it
                      <span className="grid grid-cols-[auto_minmax(0,1fr)] items-baseline gap-x-3 gap-y-1">
                        <span className="font-semibold tabular-nums">{clock(drawn.starts_at)}</span>
                        {/* Narrow, every row breaks after the dash, however long its names */}
                        <span className="flex flex-col items-start gap-1 @md:flex-row @md:flex-wrap @md:items-center @md:gap-x-2">
                          {/* A home match of the feed can be of no team of ours */}
                          {(drawn.chips[0] || drawn.host) && (
                            <span className="flex items-center gap-x-2">
                              {drawn.chips[0] && <Badge tone="primary">{drawn.chips[0]}</Badge>}
                              {/* In the host's own text, so that it ends the name when that wraps */}
                              {drawn.host ? (
                                <span>
                                  {drawn.host}
                                  {dash && <span className="ml-2">–</span>}
                                </span>
                              ) : (
                                dash && <span>–</span>
                              )}
                            </span>
                          )}
                          {drawn.chips[1] ? (
                            <Badge tone="primary">{drawn.chips[1]}</Badge>
                          ) : (
                            drawn.opponent && <span>{drawn.opponent}</span>
                          )}
                          {wide && <Badge tone="danger">{calendarTexts.tooWide}</Badge>}
                        </span>
                        <span className="col-start-2">
                          <Hint as="span">{drawn.venue}</Hint>
                        </span>
                      </span>
                    }
                  />
                  {fields.length > 0 && (
                    <div className="flex flex-col gap-4 pt-2 pl-7.5">
                      {fields.map((side) => (
                        <NameField
                          key={side}
                          full={fullName(row, side)}
                          short={short[side]}
                          refused={side === wide}
                          onName={(name) => onName(row.id, side, name)}
                        />
                      ))}
                    </div>
                  )}
                </li>
              );
            })}
          </RowList>
        </section>
      ))}
      {/* The all-day games are the cup blocks */}
      {all_day + cancelled > 0 && (
        <p className="text-muted">{calendarTexts.leftOut(all_day, cancelled)}</p>
      )}
    </>
  );
}
