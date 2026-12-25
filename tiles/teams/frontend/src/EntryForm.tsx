import { Button, FormField, SectionTitle, Select, TextInput } from "@skali/kit";
import { useId, useRef, useState, type ChangeEvent, type FormEvent } from "react";
import { dayName, type EntryValues, type Kind, type Wrong } from "./entries";

const weekdays = ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"];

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
  submitLabel,
  onSave,
  onCancel,
}: EntryFormProps) {
  const [written, setWritten] = useState<Record<string, string>>({ ...(values ?? blank[kind]) });
  const [wrong, setWrong] = useState<Wrong | null>(null);
  const [saving, setSaving] = useState(false);
  const form = useRef<HTMLFormElement>(null);
  const listId = useId();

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
    const refused = await onSave(written as unknown as EntryValues);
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
          <FormField label="Name" error={error("name")}>
            <TextInput autoFocus {...field("name")} />
          </FormField>
          <FormField label="Role" hint="Optional, such as Head coach.">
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
          <FormField label="Weekday" error={error("weekday")}>
            <Select autoFocus {...field("weekday")}>
              <option value="">Choose a weekday</option>
              {weekdays.map((day) => (
                <option key={day} value={day}>
                  {dayName(day)}
                </option>
              ))}
            </Select>
          </FormField>
          <div className="grid grid-cols-2 items-start gap-3">
            <FormField label="Starts" error={error("starts_at")}>
              <TextInput type="time" {...field("starts_at")} />
            </FormField>
            <FormField label="Ends" error={error("ends_at")}>
              <TextInput type="time" {...field("ends_at")} />
            </FormField>
          </div>
          <FormField label="Hall" hint="Optional.">
            <TextInput {...field("venue")} />
          </FormField>
          <FormField label="Note" hint="Optional, such as every other week.">
            <TextInput {...field("note")} />
          </FormField>
        </>
      )}
      <p className="text-sm">
        Everyone with access to the Teams tile sees what you write here, also over MCP.
      </p>
      <div className="flex gap-2">
        <Button type="submit" aria-disabled={saving}>
          {submitLabel}
        </Button>
        <Button variant="quiet" onClick={onCancel}>
          Cancel
        </Button>
      </div>
    </form>
  );
}
