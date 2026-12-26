import { Button, FormField, Hint, SectionTitle, TextInput, UserPlus } from "@skali/kit";
import { useId, useRef, useState, type FormEvent } from "react";

/** What an admin writes of a team that the website does not have. */
export interface TeamValues {
  name: string;
  /** Empty for a team under no heading. */
  group: string;
}

interface TeamFormProps {
  heading: string;
  /** `h3` where the form stands under a group's heading. */
  level?: "h2" | "h3";
  /** What the fields start with. */
  values: TeamValues;
  /** The groups the teams stand under now, offered while one is written. */
  groups: string[];
  submitLabel: string;
  /** Gives what is wrong with the name, or null when the form is done with. */
  onSave: (values: TeamValues) => Promise<string | null>;
  onCancel: () => void;
}

/** A manual team's name and group, to add it or to change them. */
export function TeamForm({
  heading,
  level = "h2",
  values,
  groups,
  submitLabel,
  onSave,
  onCancel,
}: TeamFormProps) {
  const [name, setName] = useState(values.name);
  const [group, setGroup] = useState(values.group);
  const [error, setError] = useState<string | undefined>();
  const [saving, setSaving] = useState(false);
  const nameInput = useRef<HTMLInputElement>(null);
  const listId = useId();

  async function submit(event: FormEvent) {
    event.preventDefault();
    if (saving) return;
    setSaving(true);
    setError(undefined);
    const wrong = await onSave({ name, group });
    setSaving(false);
    if (wrong) {
      setError(wrong);
      nameInput.current?.focus();
    }
  }

  return (
    <form onSubmit={submit} className="flex max-w-md flex-col gap-4">
      <SectionTitle as={level} icon={level === "h2" ? <UserPlus size={20} /> : undefined}>
        {heading}
      </SectionTitle>
      <FormField label="Name" error={error}>
        <TextInput
          ref={nameInput}
          autoFocus
          value={name}
          onChange={(event) => setName(event.target.value)}
        />
      </FormField>
      <FormField
        label="Group"
        hint="Optional. Write a group as it is written here to put the team under it."
      >
        <TextInput list={listId} value={group} onChange={(event) => setGroup(event.target.value)} />
      </FormField>
      <datalist id={listId}>
        {groups.map((name) => (
          <option key={name} value={name} />
        ))}
      </datalist>
      <Hint>Everyone with access to the Teams tile sees what you write here, also over MCP.</Hint>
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
