import { ApiError } from "@skali/client";
import { Badge, Button, Message, TextInput } from "@skali/kit";
import { useId, useRef, useState, type FormEvent } from "react";
import { longDate } from "./schedule";

/** A date a season is planned to sync on. */
export interface SyncDate {
  date: string;
  status: "planned" | "done" | "failed";
}

interface PlannedDatesProps {
  dates: SyncDate[];
  /**
   * Replaces the dates that are not done and gives them all as stored. Without
   * it the list is read-only.
   */
  save?: (dates: string[]) => Promise<SyncDate[]>;
}

/** Why the server refused the dates, by its reason. */
const refusals: Record<string, string> = {
  date_twice: "The same date is in the list twice.",
  date_invalid: "Choose dates from 2000 to 2099.",
};

function refusal(error: unknown): string {
  const reason = error instanceof ApiError ? error.reason : null;
  return refusals[reason ?? ""] ?? "Could not save the sync dates. Try again.";
}

const statuses = {
  planned: { said: "Planned", tone: "neutral" },
  done: { said: "Done", tone: "primary" },
  failed: { said: "Failed", tone: "danger" },
} as const;

/** The dates a season is planned to sync on: a done one stays as it is. */
export function PlannedDates({ dates, save }: PlannedDatesProps) {
  const heading = useId();
  // Keys that stay with their row when one above it is removed
  const lastKey = useRef(0);
  const rows = (of: SyncDate[]) =>
    of
      .filter((date) => date.status !== "done")
      .map((date) => ({ ...date, key: ++lastKey.current, added: false }));
  const [done, setDone] = useState(() => dates.filter((date) => date.status === "done"));
  const [editable, setEditable] = useState(() => rows(dates));
  const [saved, setSaved] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const [waiting, setWaiting] = useState(false);

  function change(next: typeof editable) {
    setEditable(next);
    setSaved(false);
  }

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!save) return;
    setSaved(false);
    setMessage(null);
    setWaiting(true);
    try {
      const stored = await save(editable.map((row) => row.date));
      setDone(stored.filter((date) => date.status === "done"));
      setEditable(rows(stored));
      setSaved(true);
    } catch (error) {
      setMessage(refusal(error));
    }
    setWaiting(false);
  }

  const shown = save ? done : dates;

  return (
    <section aria-labelledby={heading} className="flex max-w-sm flex-col gap-2">
      {/* Only shown, it stands under a tab that says the same */}
      <h3 id={heading} className={save ? "font-semibold" : "sr-only"}>
        Sync dates
      </h3>
      {dates.length === 0 && (!save || editable.length === 0) && <p>No sync dates.</p>}
      {shown.length > 0 && (
        <ul className="flex flex-col gap-1">
          {shown.map((date) =>
            save ? (
              <li key={date.date}>
                {date.date}, {date.status}
              </li>
            ) : (
              <li key={date.date} className="flex flex-wrap items-center gap-2">
                {longDate(date.date)}
                <Badge tone={statuses[date.status].tone}>{statuses[date.status].said}</Badge>
              </li>
            ),
          )}
        </ul>
      )}
      {save && (
        <form onSubmit={submit} className="flex flex-col gap-2">
          {message && <Message>{message}</Message>}
          {editable.map((row, at) => (
            <div key={row.key} className="flex flex-wrap items-center gap-2">
              <TextInput
                type="date"
                aria-label={`Sync date ${at + 1}`}
                min="2000-01-01"
                max="2099-12-31"
                required
                autoFocus={row.added}
                value={row.date}
                onChange={(event) =>
                  change(
                    editable.map((other) =>
                      other.key === row.key ? { ...other, date: event.target.value } : other,
                    ),
                  )
                }
              />
              <Button
                variant="quiet"
                onClick={() => change(editable.filter((other) => other.key !== row.key))}
              >
                Remove<span className="sr-only"> sync date {at + 1}</span>
              </Button>
              {row.status === "failed" && <span className="text-danger">Sync failed</span>}
            </div>
          ))}
          <div className="flex flex-wrap items-center gap-2">
            <Button
              variant="quiet"
              onClick={() =>
                change([
                  ...editable,
                  { date: "", status: "planned", key: ++lastKey.current, added: true },
                ])
              }
            >
              Add date
            </Button>
            <Button type="submit" disabled={waiting}>
              Save dates
            </Button>
            {/* There from the start, so that a screen reader hears it fill */}
            <span role="status">{saved && "Saved."}</span>
          </div>
        </form>
      )}
    </section>
  );
}
