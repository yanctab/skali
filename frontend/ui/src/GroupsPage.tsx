import { ApiError, type AdminTile, type Group, type UserSummary } from "@skali/client";
import {
  Badge,
  Button,
  buttonClass,
  Checkbox,
  ConfirmDialog,
  FormField,
  Message,
  PageLayout,
  Panel,
  SectionTitle,
  Select,
  TextInput,
} from "@skali/kit";
import { useEffect, useId, useState, type FormEvent } from "react";
import { Link } from "react-router";
import { client } from "./client";
import { groupMembers, nonMembers } from "./groupMembers";
import { groupGone } from "./groupRefusals";
import { Reveal } from "./Reveal";
import { useSession } from "./session";
import { notOnPanel } from "./tileMarks";
import { tileGone, tileRefusal } from "./tileRefusals";
import { useGroupChange, type Lists } from "./useGroupChange";

interface ChangeProps {
  onChanged: () => Promise<Lists | undefined>;
  /** Told what no longer exists, which only the page can go on showing. */
  onGone: (message: string | null) => void;
}

function CreateGroup({ onChanged, onGone }: ChangeProps) {
  const { message, waiting, change } = useGroupChange(onChanged, onGone);
  const heading = useId();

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
    <section aria-labelledby={heading} className="mb-6">
      <Panel>
        <SectionTitle id={heading}>Create a group</SectionTitle>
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
      </Panel>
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
                <p className="text-sm text-muted">{user.email}</p>
              </div>
              <Button
                variant="quiet"
                size="sm"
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
              <Select name="user" required defaultValue="">
                <option value="">Choose a user</option>
                {others.map((user) => (
                  <option key={user.id} value={user.id}>
                    {user.display_name} ({user.email})
                  </option>
                ))}
              </Select>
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

/** The page's lists after reading anew; the tiles are null if they could not be read. */
type PageLists = Lists & { tiles: AdminTile[] | null };

interface TilesProps extends Pick<ChangeProps, "onGone"> {
  group: Group;
  /** Every tile of the build. Null if they could not be loaded. */
  tiles: AdminTile[] | null;
  onChanged: () => Promise<PageLists | undefined>;
}

/** A box per tile of the build, ticked when the group has the tile. */
function Tiles({ group, tiles, onChanged, onGone }: TilesProps) {
  const [message, setMessage] = useState<string | null>(null);
  const [waiting, setWaiting] = useState(false);

  async function tick(tile: AdminTile, granted: boolean) {
    if (waiting) {
      return;
    }
    setMessage(null);
    onGone(null);
    setWaiting(true);
    let refused: { error: unknown } | null = null;
    try {
      const grant = { group: group.name };
      await (granted ? client.grantTile(tile.id, grant) : client.revokeTile(tile.id, grant));
    } catch (error) {
      refused = { error };
    }
    const lists = await onChanged();
    if (refused) {
      explain(refused.error, tile.id, granted, lists);
    }
    setWaiting(false);
  }

  /**
   * The server's 404 does not tell whether the group, the tile or the grant is
   * missing, so the lists read after it have to.
   */
  function explain(error: unknown, tileId: string, granted: boolean, lists?: PageLists) {
    if (!(error instanceof ApiError && error.status === 404)) {
      setMessage(tileRefusal(error));
      return;
    }
    const current = lists?.groups.find((other) => other.name === group.name);
    if (lists && !current) {
      onGone(groupGone);
    } else if (lists?.tiles && !lists.tiles.some((tile) => tile.id === tileId)) {
      setMessage(tileGone);
    } else if (current?.tiles.includes(tileId) !== granted) {
      // Without an answer to go by, no more can be said
      setMessage(tileRefusal(null));
    }
  }

  return (
    <details>
      <summary className="cursor-pointer font-semibold">Tiles</summary>
      <div className="mt-3 flex flex-col gap-3">
        {!tiles && <Message>The tiles could not be loaded.</Message>}
        {tiles?.length === 0 && <p>This build has no tiles.</p>}
        {tiles && tiles.length > 0 && (
          <fieldset className="min-w-0">
            <legend className="mb-2 text-sm text-muted">
              Tiles the group {group.title} may see
            </legend>
            <ul className="flex flex-col gap-2">
              {tiles.map((tile) => (
                <li key={tile.id}>
                  {/* Not `disabled`, which would take the keyboard focus off the box */}
                  <Checkbox
                    checked={group.tiles.includes(tile.id)}
                    aria-disabled={waiting}
                    onChange={(event) => void tick(tile, event.target.checked)}
                    label={
                      <span className="flex min-w-0 flex-wrap items-baseline gap-x-2">
                        <span>{tile.title}</span>
                        {!tile.enabled && <Badge tone="danger">Switched off</Badge>}
                        {openTo(tile) && <Badge tone="accent">{openTo(tile)}</Badge>}
                        {!tile.on_panel && <span className="text-sm text-muted">{notOnPanel}</span>}
                      </span>
                    }
                  />
                </li>
              ))}
            </ul>
          </fieldset>
        )}
        {message && <Message>{message}</Message>}
      </div>
    </details>
  );
}

/** Said of a tile that the group's members have whether or not it is ticked. */
function openTo(tile: AdminTile): string | null {
  // A public grant only counts for a tile whose rule is public
  if (tile.grants.includes("public") && tile.rule?.kind === "public") {
    return "Open to the public";
  }
  return tile.grants.includes("logged_in") ? "Open to all logged-in users" : null;
}

function GroupItem({
  group,
  users,
  tiles,
  onChanged,
  onGone,
}: GroupProps & Pick<TilesProps, "tiles" | "onChanged">) {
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
    <li className="break-words">
      <Panel>
        <div className="flex flex-col gap-1">
          <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
            <p className="min-w-0 text-lg font-semibold">{group.title}</p>
            <Badge>
              {count} {count === 1 ? "member" : "members"}
            </Badge>
          </div>
          <p className="text-sm text-muted">{group.name}</p>
        </div>
        <div
          role="group"
          aria-label={`Actions for ${group.name}`}
          className="-mx-3 flex flex-wrap gap-2"
        >
          <Button variant="quiet" size="sm" disabled={waiting} onClick={() => setRenaming(true)}>
            Rename
          </Button>
          <Button variant="quiet" size="sm" disabled={waiting} onClick={() => setDeleting(true)}>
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
            <Button variant="quiet" onClick={() => setRenaming(false)}>
              Cancel
            </Button>
          </form>
        )}
        {message && <Message>{message}</Message>}
        <div className="flex flex-col gap-3 border-t border-border pt-3">
          <Members group={group} users={users} onChanged={onChanged} onGone={onGone} />
          <Tiles group={group} tiles={tiles} onChanged={onChanged} onGone={onGone} />
        </div>
        {deleting && (
          <ConfirmDialog
            confirmLabel="Delete group"
            destructive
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
      </Panel>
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
    <PageLayout
      title="Groups"
      actions={
        <Link
          to="/admin/groups/tile-access"
          // The band's colour, not the one a link has
          className={`${buttonClass("ghost")} text-inherit no-underline`}
        >
          Tile access
        </Link>
      }
    >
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
