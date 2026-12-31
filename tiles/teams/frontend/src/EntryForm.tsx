import {
  Button,
  capitalised,
  FormField,
  Hint,
  PersonSelect,
  SectionTitle,
  Select,
  TextInput,
} from "@skali/kit";
import { useEffect, useId, useRef, useState, type ChangeEvent, type FormEvent } from "react";
import { dayName, weekdays, type EntryValues, type Kind, type Wrong } from "./entries";
import { teamsTexts } from "./texts";
import { people, type User, type UserList } from "./UserForm";

/** A form that adds starts empty: nothing is guessed. */
const blank = {
  coach: { name: "", role: "" },
  practice: { weekday: "", starts_at: "", ends_at: "", venue: "", note: "" },
};

interface EntryFormProps {
  kind: Kind;
  heading: string;
  /** `h3` where the form stands under another heading of a panel. */
  level?: "h2" | "h3";
  /** What the fields of an entry that is changed start with. */
  values?: EntryValues;
  /** The roles the coaches have now, offered while one is written. */
  roles?: string[];
  /** Reads the users a coach's name is picked among. */
  readUsers?: (name: string) => Promise<UserList>;
  submitLabel: string;
  /** Gives what is wrong with a field, or null when the form is done with. */
  onSave: (values: EntryValues) => Promise<Wrong | null>;
  onCancel: () => void;
}

/** A coach or a weekly practice, to add one by hand or to change one. */
export function EntryForm({
  kind,
  heading,
  level = "h2",
  values,
  roles = [],
  readUsers,
  submitLabel,
  onSave,
  onCancel,
}: EntryFormProps) {
  // The user of a coach is what is picked, not one of the written fields
  const { user, ...fields } = (values ?? blank[kind]) as Record<string, string> & { user?: number };
  const [written, setWritten] = useState<Record<string, string>>(fields);
  const [wrong, setWrong] = useState<Wrong | null>(null);
  const [saving, setSaving] = useState(false);
  const form = useRef<HTMLFormElement>(null);
  const listId = useId();
  const [users, setUsers] = useState<User[]>([]);
  const [picked, setPicked] = useState<number | null>(user ?? null);

  useEffect(() => {
    // Without the list the name is still kept, as a name only
    if (kind === "coach")
      readUsers?.("").then(
        (read) => setUsers(read.users),
        () => {},
      );
    // Read when the form opens: `readUsers` is another function at each drawing
  }, [kind]);

  const field = (name: string) => ({
    name,
    value: written[name],
    onChange: (event: ChangeEvent<HTMLInputElement | HTMLSelectElement>) =>
      setWritten((before) => ({ ...before, [name]: event.target.value })),
  });
  const error = (name: string) => (wrong?.field === name ? wrong.words : undefined);

  async function submit(event: FormEvent) {
    event.preventDefault();
    if (saving) return;
    setSaving(true);
    setWrong(null);
    const entry = picked === null ? written : { ...written, user: picked };
    const refused = await onSave(entry as unknown as EntryValues);
    setSaving(false);
    if (refused) {
      setWrong(refused);
      form.current?.querySelector<HTMLElement>(`[name="${refused.field}"]`)?.focus();
    }
  }

  return (
    <form ref={form} onSubmit={submit} className="flex max-w-md min-w-0 flex-col gap-4">
      <SectionTitle as={level}>{heading}</SectionTitle>
      {kind === "coach" ? (
        <>
          <PersonSelect
            autoFocus
            name="name"
            label={teamsTexts.name}
            people={people(users)}
            value={written.name}
            picked={picked}
            onChange={(name, user) => {
              setWritten((before) => ({ ...before, name }));
              setPicked(user);
            }}
            hint={teamsTexts.pickCoachHint}
            error={error("name")}
          />
          <FormField label={teamsTexts.role} hint={teamsTexts.roleHint}>
            <TextInput list={listId} {...field("role")} />
          </FormField>
          <datalist id={listId}>
            {roles.map((role) => (
              <option key={role} value={role} />
            ))}
          </datalist>
        </>
      ) : (
        <>
          <FormField label={teamsTexts.weekday} error={error("weekday")}>
            <Select autoFocus {...field("weekday")}>
              <option value="">{teamsTexts.chooseWeekday}</option>
              {weekdays.map((day) => (
                <option key={day} value={day}>
                  {capitalised(dayName(day))}
                </option>
              ))}
            </Select>
          </FormField>
          <div className="grid grid-cols-2 items-start gap-3">
            <FormField label={teamsTexts.starts} error={error("starts_at")}>
              <TextInput type="time" {...field("starts_at")} />
            </FormField>
            <FormField label={teamsTexts.ends} error={error("ends_at")}>
              <TextInput type="time" {...field("ends_at")} />
            </FormField>
          </div>
          <FormField label={teamsTexts.hall} hint={teamsTexts.optional}>
            <TextInput {...field("venue")} />
          </FormField>
          <FormField label={teamsTexts.note} hint={teamsTexts.noteHint}>
            <TextInput {...field("note")} />
          </FormField>
        </>
      )}
      <Hint>{teamsTexts.seenByAll}</Hint>
      <div className="flex gap-2">
        <Button type="submit" aria-disabled={saving}>
          {submitLabel}
        </Button>
        <Button variant="quiet" onClick={onCancel}>
          {teamsTexts.cancel}
        </Button>
      </div>
    </form>
  );
}
