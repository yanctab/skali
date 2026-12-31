import { ApiError } from "@skali/client";
import {
  Button,
  Checkbox,
  FormField,
  Message,
  Select,
  TextInput,
  capitalised,
  inWords,
} from "@skali/kit";
import { useState, type FormEvent } from "react";
import { calendarTexts } from "../texts";
import { changes } from "./changes";

export interface Schedule {
  enabled: boolean;
  /** 1 is Monday, 7 is Sunday. */
  weekday: number;
  subject_template: string;
}

/** A day of each weekday, Monday first, to name the weekday by. */
const WEEKDAYS = [1, 2, 3, 4, 5, 6, 7].map((day) => `2024-01-0${day}`);

/** The server's limit, in characters of the subject as it is written. */
const SUBJECT_MOST = 150;

/** Why a subject is refused, by the server's reason. */
export function refusal(reason: string | null): string | undefined {
  if (reason === "subject_too_long") return calendarTexts.subjectTooLong;
  if (reason === "subject_empty") return calendarTexts.subjectEmpty;
  if (reason === "subject_placeholder_unknown") return calendarTexts.subjectPlaceholderUnknown;
  if (reason === "subject_brace_stray") return calendarTexts.subjectBraceStray;
}

type Save = (change: Partial<Schedule>) => Promise<unknown>;

interface Props {
  stored: Schedule;
  save: Save;
}

/**
 * Saves only what differs from `stored`, so that a default is not stored. A new
 * subject that the server would find too long is refused here.
 */
export async function saveSchedule(save: Save, stored: Schedule, schedule: Schedule) {
  const change = changes(stored, schedule);
  // The server counts characters, not the UTF-16 units of `length`
  if ([...(change.subject_template ?? "")].length > SUBJECT_MOST) {
    throw new ApiError(400, "subject_too_long");
  }
  return save(change);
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
      setSaid(calendarTexts.weeklyMailSaved);
    } catch (error) {
      const why = error instanceof ApiError ? refusal(error.reason) : undefined;
      if (why) setRefused(why);
      else setFailed(true);
    }
    setSaving(false);
  }

  return (
    <form onSubmit={submit} className="flex flex-col items-start gap-3">
      <Checkbox
        label={calendarTexts.weeklyMailEnabled}
        checked={schedule.enabled}
        onChange={(event) => change({ enabled: event.target.checked })}
      />
      <div className="self-stretch">
        <FormField label={calendarTexts.sendDay} hint={calendarTexts.sendDayHint}>
          <Select
            value={schedule.weekday}
            onChange={(event) => change({ weekday: Number(event.target.value) })}
          >
            {WEEKDAYS.map((day, at) => (
              <option key={day} value={at + 1}>
                {capitalised(inWords(day, { weekday: "long" }))}
              </option>
            ))}
          </Select>
        </FormField>
      </div>
      <div className="self-stretch">
        <FormField
          label={calendarTexts.mailSubject}
          hint={calendarTexts.subjectHint}
          error={refused}
        >
          <TextInput
            value={schedule.subject_template}
            onChange={(event) => change({ subject_template: event.target.value })}
          />
        </FormField>
      </div>
      {refused && <Message>{calendarTexts.subjectRefused}</Message>}
      {failed && <Message>{calendarTexts.weeklyMailNotSaved}</Message>}
      <Button type="submit" aria-disabled={saving}>
        {calendarTexts.saveWeeklyMail}
      </Button>
      <p role="status" className={said ? "" : "sr-only"}>
        {said}
      </p>
    </form>
  );
}
