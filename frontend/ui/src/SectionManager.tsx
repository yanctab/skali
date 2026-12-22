// The controls of the edit view for the panel's sections. Each change is saved
// at once, and `onChanged` then has the panel fetched again.

import { ApiError } from "@skali/client";
import { Button, ConfirmDialog, FormField, Message, TextInput } from "@skali/kit";
import { useState, type FormEvent } from "react";
import { client } from "./client";

/** Why the server refused a change, by its reason. */
const refusals: Record<string, string> = {
  empty_title: "A section needs a title.",
  not_found: "That section no longer exists.",
};

function refusal(error: unknown): string {
  const reason = error instanceof ApiError ? error.reason : null;
  return refusals[reason ?? ""] ?? "Could not change the section. Try again.";
}

function useChange(onChanged: () => void) {
  const [message, setMessage] = useState<string | null>(null);
  const [waiting, setWaiting] = useState(false);

  /** Makes a change; false when it was refused or failed. */
  async function change(make: () => Promise<void>): Promise<boolean> {
    setMessage(null);
    setWaiting(true);
    try {
      await make();
      return true;
    } catch (error) {
      setMessage(refusal(error));
      return false;
    } finally {
      setWaiting(false);
      // After a refusal too: the panel may be why
      onChanged();
    }
  }

  return { message, waiting, change };
}

/** Moves a section one step up (-1) or down (1). */
async function move(id: number, step: -1 | 1): Promise<void> {
  const sections = await client.listSections();
  const from = sections.findIndex((section) => section.id === id);
  const moved = sections[from];
  const other = sections[from + step];
  if (moved === undefined || other === undefined) {
    return;
  }
  if (moved.position !== other.position) {
    await client.updateSection(moved.id, { position: other.position });
    await client.updateSection(other.id, { position: moved.position });
    return;
  }
  // Swapping equal positions would change nothing, so all are numbered anew
  const order = [...sections];
  order[from] = other;
  order[from + step] = moved;
  for (const [position, section] of order.entries()) {
    if (section.position !== position) {
      await client.updateSection(section.id, { position });
    }
  }
}

interface SectionHeadingProps {
  id: number;
  title: string;
  /** No section is above this one. */
  first: boolean;
  /** No section is below this one. */
  last: boolean;
  onChanged: () => void;
}

/** A section's heading with what can be done with it. */
export function SectionHeading({ id, title, first, last, onChanged }: SectionHeadingProps) {
  const [renaming, setRenaming] = useState(false);
  const [deleting, setDeleting] = useState(false);
  const { message, waiting, change } = useChange(onChanged);

  async function rename(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const typed = String(new FormData(event.currentTarget).get("title"));
    if (await change(() => client.updateSection(id, { title: typed }))) {
      setRenaming(false);
    }
  }

  return (
    <div className="mb-3.5 flex flex-col gap-2">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <h2 className="min-w-0 font-body text-[1.1875rem] font-bold break-words">{title}</h2>
        <div role="group" aria-label={`Section ${title}`} className="flex flex-wrap gap-2 text-sm">
          <Button variant="outline" disabled={waiting} onClick={() => setRenaming(true)}>
            Rename
          </Button>
          <Button
            variant="outline"
            disabled={waiting || first}
            onClick={() => void change(() => move(id, -1))}
          >
            Move up
          </Button>
          <Button
            variant="outline"
            disabled={waiting || last}
            onClick={() => void change(() => move(id, 1))}
          >
            Move down
          </Button>
          <Button variant="outline" disabled={waiting} onClick={() => setDeleting(true)}>
            Delete
          </Button>
        </div>
      </div>
      {renaming && (
        <form onSubmit={rename} className="flex flex-wrap items-end gap-2">
          <FormField label="Section title">
            <TextInput name="title" defaultValue={title} autoFocus />
          </FormField>
          {/* Accent: the primary colour is too weak on the dark panel */}
          <Button variant="accent" type="submit" disabled={waiting}>
            Save
          </Button>
          <Button variant="outline" onClick={() => setRenaming(false)}>
            Cancel
          </Button>
        </form>
      )}
      {message && <Message>{message}</Message>}
      {deleting && (
        <ConfirmDialog
          confirmLabel="Delete section"
          onCancel={() => setDeleting(false)}
          onConfirm={() => {
            setDeleting(false);
            void change(() => client.deleteSection(id));
          }}
        >
          Delete the section "{title}"? Its tiles stay on the panel, without a heading.
        </ConfirmDialog>
      )}
    </div>
  );
}

/** Adds a section at the end of the panel. */
export function AddSection({ onChanged }: { onChanged: () => void }) {
  const { message, waiting, change } = useChange(onChanged);

  async function add(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const element = event.currentTarget;
    const title = String(new FormData(element).get("title"));
    if (await change(() => client.createSection({ title }))) {
      element.reset();
    }
  }

  return (
    <form onSubmit={add} className="flex flex-col items-start gap-2">
      {message && <Message>{message}</Message>}
      <div className="flex flex-wrap items-end gap-2">
        <FormField label="New section">
          <TextInput name="title" />
        </FormField>
        <Button variant="accent" type="submit" disabled={waiting}>
          Add section
        </Button>
      </div>
    </form>
  );
}
