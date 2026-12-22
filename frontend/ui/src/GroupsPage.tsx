import type { Group } from "@skali/client";
import { Button, ConfirmDialog, FormField, Message, PageLayout, TextInput } from "@skali/kit";
import { useEffect, useState, type FormEvent } from "react";
import { client } from "./client";
import { groupRefusal } from "./groupRefusals";
import { useSession } from "./session";

/** Makes changes; `onChanged` follows each one, refused or not. */
function useChange(onChanged: () => Promise<void>) {
  const [message, setMessage] = useState<string | null>(null);
  const [waiting, setWaiting] = useState(false);

  /**
   * False when the change was refused or failed. `failed` is shown if the
   * server gives no account of that.
   */
  async function change(call: () => Promise<void>, failed: string): Promise<boolean> {
    setMessage(null);
    setWaiting(true);
    try {
      await call();
      return true;
    } catch (error) {
      setMessage(groupRefusal(error, failed));
      return false;
    } finally {
      // The buttons wait for the list too, so that they never offer what was just done
      await onChanged();
      setWaiting(false);
    }
  }

  return { message, waiting, change };
}

function CreateGroup({ onChanged }: { onChanged: () => Promise<void> }) {
  const { message, waiting, change } = useChange(onChanged);

  async function create(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const element = event.currentTarget;
    const form = new FormData(element);
    const name = String(form.get("name"));
    // Without a title, the server takes the name
    const title = String(form.get("title")).trim() || undefined;
    if (
      await change(
        () => client.createGroup({ name, title }),
        "Could not create the group. Try again.",
      )
    ) {
      element.reset();
    }
  }

  return (
    <section aria-labelledby="create-group" className="mb-6 flex flex-col gap-3">
      <h2 id="create-group" className="text-lg font-semibold">
        Create a group
      </h2>
      <form onSubmit={create} className="flex flex-col gap-3 sm:flex-row sm:items-end">
        <FormField label="Name">
          <TextInput name="name" required autoCapitalize="none" />
        </FormField>
        <FormField label="Title (optional)">
          <TextInput name="title" />
        </FormField>
        <Button type="submit" disabled={waiting}>
          Create
        </Button>
      </form>
      {message && <Message>{message}</Message>}
    </section>
  );
}

function GroupItem({ group, onChanged }: { group: Group; onChanged: () => Promise<void> }) {
  const [renaming, setRenaming] = useState(false);
  const [deleting, setDeleting] = useState(false);
  const { message, waiting, change } = useChange(onChanged);
  const count = group.members.length;

  async function rename(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const name = String(new FormData(event.currentTarget).get("name"));
    if (
      await change(
        () => client.renameGroup(group.name, name),
        "Could not rename the group. Try again.",
      )
    ) {
      setRenaming(false);
    }
  }

  return (
    <li className="flex flex-col gap-3 rounded-lg border border-text/15 bg-surface p-4 break-words">
      <div>
        <p className="font-semibold">{group.title}</p>
        <p className="text-sm text-text/70">
          {group.name} · {count} {count === 1 ? "member" : "members"}
        </p>
      </div>
      <div role="group" aria-label={`Actions for ${group.name}`} className="flex flex-wrap gap-2">
        <Button variant="outline" disabled={waiting} onClick={() => setRenaming(true)}>
          Rename
        </Button>
        <Button variant="outline" disabled={waiting} onClick={() => setDeleting(true)}>
          Delete
        </Button>
      </div>
      {renaming && (
        <form onSubmit={rename} className="flex flex-wrap items-end gap-2">
          <FormField label="New name">
            <TextInput
              name="name"
              defaultValue={group.name}
              required
              autoCapitalize="none"
              autoFocus
            />
          </FormField>
          <Button type="submit" disabled={waiting}>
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
          confirmLabel="Delete group"
          onCancel={() => setDeleting(false)}
          onConfirm={() => {
            setDeleting(false);
            void change(
              () => client.deleteGroup(group.name),
              "Could not delete the group. Try again.",
            );
          }}
        >
          Delete the group "{group.title}"? Its members lose the access it gives them.
        </ConfirmDialog>
      )}
    </li>
  );
}

export function GroupsPage() {
  const { refresh } = useSession();
  // Null until the server has answered
  const [groups, setGroups] = useState<Group[] | null>(null);
  const [failed, setFailed] = useState(false);

  async function load() {
    try {
      setGroups(await client.listGroups());
      setFailed(false);
    } catch {
      setFailed(true);
    }
  }

  useEffect(() => {
    void load();
  }, []);

  // The admin may be in the group, so who is logged in is asked too
  async function reload() {
    await Promise.all([load(), refresh()]);
  }

  return (
    <PageLayout title="Groups">
      <CreateGroup onChanged={reload} />
      {failed && <Message>The groups could not be loaded.</Message>}
      {groups?.length === 0 && <p>No groups yet.</p>}
      <ul aria-label="Groups" className="flex flex-col gap-3">
        {groups?.map((group) => (
          <GroupItem key={group.name} group={group} onChanged={reload} />
        ))}
      </ul>
    </PageLayout>
  );
}
