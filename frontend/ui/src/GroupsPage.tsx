import type { AdminTile, Group, UserSummary } from "@skali/client";
import { Button, ConfirmDialog, FormField, Message, PageLayout, TextInput } from "@skali/kit";
import { useEffect, useState, type FormEvent } from "react";
import { client } from "./client";
import { grantedTiles } from "./grantedTiles";
import { groupMembers, nonMembers } from "./groupMembers";
import { Reveal } from "./Reveal";
import { useSession } from "./session";
import { useGroupChange, type Lists } from "./useGroupChange";

interface ChangeProps {
  onChanged: () => Promise<Lists | undefined>;
  /** Told what no longer exists, which only the page can go on showing. */
  onGone: (message: string | null) => void;
}

function CreateGroup({ onChanged, onGone }: ChangeProps) {
  const { message, waiting, change } = useGroupChange(onChanged, onGone);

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

interface GroupProps extends ChangeProps {
  group: Group;
  /**
   * Every account, to show members as people and to choose new ones from.
   * Null if they could not be loaded.
   */
  users: UserSummary[] | null;
}

/** Who is in the group, with adding and removing. */
function Members({ group, users, onChanged, onGone }: GroupProps) {
  const { message, waiting, change } = useGroupChange(onChanged, onGone);
  const members = users && groupMembers(group, users);
  const others = users ? nonMembers(group, users) : [];

  async function add(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const user = Number(new FormData(event.currentTarget).get("user"));
    await change(() => client.addMember(group.name, user), "Could not add the member. Try again.", {
      userId: user,
      groupName: group.name,
    });
  }

  return (
    <details>
      <summary className="cursor-pointer font-semibold">Members</summary>
      <div className="mt-3 flex flex-col gap-3">
        {!members && <Message>The users could not be loaded.</Message>}
        {members?.length === 0 && <p>No members yet.</p>}
        <ul aria-label={`Members of ${group.name}`} className="flex flex-col gap-2">
          {members?.map((user) => (
            <li key={user.id} className="flex flex-wrap items-center justify-between gap-2">
              <div className="min-w-0">
                <p>{user.display_name}</p>
                <p className="text-sm text-text/70">{user.email}</p>
              </div>
              <Button
                variant="outline"
                aria-label={`Remove ${user.email}`}
                disabled={waiting}
                onClick={() =>
                  void change(
                    () => client.removeMember(group.name, user.id),
                    "Could not remove the member. Try again.",
                    { userId: user.id, groupName: group.name },
                  )
                }
              >
                Remove
              </Button>
            </li>
          ))}
        </ul>
        {others.length > 0 && (
          <form onSubmit={add} className="flex flex-col gap-2 sm:flex-row sm:items-end">
            <FormField label="Add a member">
              <select
                name="user"
                required
                defaultValue=""
                className="min-w-0 rounded-md border border-text/30 bg-surface px-3 py-2"
              >
                <option value="">Choose a user</option>
                {others.map((user) => (
                  <option key={user.id} value={user.id}>
                    {user.display_name} ({user.email})
                  </option>
                ))}
              </select>
            </FormField>
            <Button type="submit" disabled={waiting}>
              Add
            </Button>
          </form>
        )}
        {message && <Message>{message}</Message>}
      </div>
    </details>
  );
}

/** What the group has been let use; grants are not edited here. */
function GrantedTiles({ group, tiles }: { group: Group; tiles: AdminTile[] | null }) {
  const granted = tiles && grantedTiles(tiles, group.name);

  return (
    <details>
      <summary className="cursor-pointer font-semibold">Tiles</summary>
      <div className="mt-3">
        {!granted && <Message>The tiles could not be loaded.</Message>}
        {granted?.length === 0 && <p>No tiles are granted to this group.</p>}
        <ul aria-label={`Tiles granted to ${group.name}`} className="flex flex-col gap-1">
          {granted?.map((tile) => (
            <li key={tile.id} className="flex flex-wrap items-baseline gap-2">
              <span>{tile.title}</span>
              {!tile.enabled && <span className="text-sm text-text/70">Switched off</span>}
            </li>
          ))}
        </ul>
      </div>
    </details>
  );
}

function GroupItem({
  group,
  users,
  tiles,
  onChanged,
  onGone,
}: GroupProps & { tiles: AdminTile[] | null }) {
  const [renaming, setRenaming] = useState(false);
  const [deleting, setDeleting] = useState(false);
  const { message, waiting, change } = useGroupChange(onChanged, onGone);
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
      <Members group={group} users={users} onChanged={onChanged} onGone={onGone} />
      <GrantedTiles group={group} tiles={tiles} />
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
  // Null until the server has answered. Kept together: a group's members and
  // tiles are told from the other two, and before those it would show none.
  // Either of the two is null if it could not be loaded
  const [answer, setAnswer] = useState<{
    groups: Group[];
    users: UserSummary[] | null;
    tiles: AdminTile[] | null;
  } | null>(null);
  const [failed, setFailed] = useState(false);
  const [gone, setGone] = useState<string | null>(null);

  async function load() {
    // The list needs only the groups: the other two fail on their own
    try {
      const [groups, users, tiles] = await Promise.all([
        client.listGroups(),
        client.listUsers().catch(() => null),
        client.listAdminTiles().catch(() => null),
      ]);
      setAnswer({ groups, users, tiles });
      setFailed(false);
      return { groups, users, tiles };
    } catch {
      setFailed(true);
    }
  }

  useEffect(() => {
    void load();
  }, []);

  // The admin may be in the group, so who is logged in is asked too
  async function reload() {
    const [lists] = await Promise.all([load(), refresh()]);
    return lists;
  }

  return (
    <PageLayout title="Groups">
      <CreateGroup onChanged={reload} onGone={setGone} />
      {failed && <Message>The groups could not be loaded.</Message>}
      {gone && (
        <Reveal>
          <Message>{gone}</Message>
        </Reveal>
      )}
      {answer?.groups.length === 0 && <p>No groups yet.</p>}
      <ul aria-label="Groups" className="flex flex-col gap-3">
        {answer?.groups.map((group) => (
          <GroupItem
            key={group.name}
            group={group}
            users={answer.users}
            tiles={answer.tiles}
            onChanged={reload}
            onGone={setGone}
          />
        ))}
      </ul>
    </PageLayout>
  );
}
