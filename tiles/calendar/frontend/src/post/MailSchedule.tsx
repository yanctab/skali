import { ApiError } from "@skali/client";
import { Button, Checkbox, FormField, Message, Select, TextInput } from "@skali/kit";
import { useState, type FormEvent } from "react";
import { changes } from "./changes";

export interface Schedule {
  enabled: boolean;
  /** 1 is Monday, 7 is Sunday. */
  weekday: number;
  subject_template: string;
}

const WEEKDAYS = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];

const REFUSALS: Record<string, string> = {
  subject_empty: "Write a subject for the mail.",
  subject_placeholder_unknown:
    "The subject has a placeholder that does not exist. It can use {datum}.",
  subject_brace_stray:
    "The subject has a brace that does not belong to a placeholder. Write {datum} with both braces.",
};

type Save = (change: Partial<Schedule>) => Promise<unknown>;

interface Props {
  stored: Schedule;
  save: Save;
}

/** Saves only what differs from `stored`, so that a default is not stored. */
export function saveSchedule(save: Save, stored: Schedule, schedule: Schedule) {
  return save(changes(stored, schedule));
}

/** Whether the post is mailed every week, on which day and under what subject. */
export function MailSchedule({ stored, save }: Props) {
  const [schedule, setSchedule] = useState<Schedule>({
    enabled: stored.enabled,
    weekday: stored.weekday,
    subject_template: stored.subject_template,
  });
  // What the server has, which a save is compared with
  const [saved, setSaved] = useState<Schedule>(schedule);
  const [saving, setSaving] = useState(false);
  const [said, setSaid] = useState<string | null>(null);
  const [refused, setRefused] = useState<string | undefined>(undefined);
  const [failed, setFailed] = useState(false);

  function change(changed: Partial<Schedule>) {
    setSchedule({ ...schedule, ...changed });
    setSaid(null);
  }

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setSaid(null);
    setRefused(undefined);
    setFailed(false);
    setSaving(true);
    try {
      await saveSchedule(save, saved, schedule);
      setSaved(schedule);
      setSaid("Weekly mail saved.");
    } catch (error) {
      const why = error instanceof ApiError ? REFUSALS[error.reason ?? ""] : undefined;
      if (why) setRefused(why);
      else setFailed(true);
    }
    setSaving(false);
  }

  return (
    <form onSubmit={submit} className="flex flex-col items-start gap-3">
      <Checkbox
        label="Mail the weekend post every week"
        checked={schedule.enabled}
        onChange={(event) => change({ enabled: event.target.checked })}
      />
      <div className="self-stretch">
        <FormField
          label="Day to send"
          hint="The mail is about the first weekend that starts after this day."
        >
          <Select
            value={schedule.weekday}
            onChange={(event) => change({ weekday: Number(event.target.value) })}
          >
            {WEEKDAYS.map((day, at) => (
              <option key={day} value={at + 1}>
                {day}
              </option>
            ))}
          </Select>
        </FormField>
      </div>
      <div className="self-stretch">
        <FormField
          label="Subject"
          hint="{datum} is replaced with the weekend's dates, such as 3–4 januari."
          error={refused}
        >
          <TextInput
            value={schedule.subject_template}
            onChange={(event) => change({ subject_template: event.target.value })}
          />
        </FormField>
      </div>
      {refused && <Message>Nothing was saved. Correct the subject.</Message>}
      {failed && <Message>Could not save the weekly mail. Try again.</Message>}
      <Button type="submit" disabled={saving}>
        Save weekly mail
      </Button>
      <p role="status" className={said ? "" : "sr-only"}>
        {said}
      </p>
    </form>
  );
}
