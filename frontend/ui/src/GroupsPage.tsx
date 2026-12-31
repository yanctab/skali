import { ApiError, type AdminTile, type Group, type UserSummary } from "@skali/client";
import {
  Badge,
  Button,
  Checkbox,
  ConfirmDialog,
  FormField,
  Hint,
  Message,
  PageLayout,
  Panel,
  SectionTitle,
  Select,
  Summary,
  TextInput,
  focusWhenGone,
  rowsBeside,
} from "@skali/kit";
import { Users } from "lucide-react";
import { useEffect, useId, useState, type FormEvent } from "react";
import { client } from "./client";
import { byTitle, groupMembers, nonMembers } from "./groupMembers";
import { Reveal } from "./Reveal";
import { useSession } from "./session";
import { groupsTexts } from "./texts/groups";
import { tileRefusal } from "./tileRefusals";
import { useGroupChange, type Lists } from "./useGroupChange";
import { who } from "./userQuery";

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
    if (await change(() => client.createGroup({ name, title }), groupsTexts.createFailed)) {
      element.reset();
    }
  }

  return (
    <section aria-labelledby={heading}>
      <Panel>
        <SectionTitle id={heading} icon={<Users size={20} />}>
          {groupsTexts.createHeading}
        </SectionTitle>
        <form onSubmit={create} className="flex flex-col gap-3 sm:flex-row sm:items-end">
          <FormField label={groupsTexts.name}>
            <TextInput name="name" required autoCapitalize="none" />
          </FormField>
          <FormField label={groupsTexts.titleOptional}>
            <TextInput name="title" />
          </FormField>
          <Button type="submit" aria-disabled={waiting}>
            {groupsTexts.create}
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
    const form = event.currentTarget;
    const user = Number(new FormData(form).get("user"));
    // The form goes with the last user to add
    const section = form.closest("details");
    focusWhenGone(form, () => [section?.querySelector("summary")]);
    await change(() => client.addMember(group.name, user), groupsTexts.addMemberFailed, {
      userId: user,
      groupName: group.name,
    });
  }

  return (
    <details>
      <Summary>{groupsTexts.members}</Summary>
      <div className="mt-3 flex flex-col gap-3">
        {!members && <Message>{groupsTexts.usersLoadFailed}</Message>}
        {members?.length === 0 && <p>{groupsTexts.noMembers}</p>}
        <ul aria-label={groupsTexts.membersOf(group.name)} className="flex flex-col gap-2">
          {members?.map((user) => (
            <li
              key={user.id}
              tabIndex={-1}
              className="flex flex-wrap items-center justify-between gap-2"
            >
              <div className="min-w-0">
                <p>{user.display_name}</p>
                {user.email && <Hint>{user.email}</Hint>}
              </div>
              <Button
                variant="quiet"
                size="sm"
                aria-label={groupsTexts.removeMember(who(user))}
                aria-disabled={waiting}
                onClick={(event) => {
                  const from = event.currentTarget;
                  const beside = rowsBeside(from);
                  const section = from.closest("details");
                  focusWhenGone(from, () => [...beside, section?.querySelector("summary")]);
                  void change(
                    () => client.removeMember(group.name, user.id),
                    groupsTexts.removeMemberFailed,
                    { userId: user.id, groupName: group.name },
                  );
                }}
              >
                {groupsTexts.remove}
              </Button>
            </li>
          ))}
        </ul>
        {others.length > 0 && (
          <form onSubmit={add} className="flex flex-col gap-2 sm:flex-row sm:items-end">
            <FormField label={groupsTexts.addMember}>
              <Select name="user" required defaultValue="">
                <option value="">{groupsTexts.chooseUser}</option>
                {others.map((user) => (
                  <option key={user.id} value={user.id}>
                    {user.display_name}
                    {user.email && ` (${user.email})`}
                  </option>
                ))}
              </Select>
            </FormField>
            <Button type="submit" aria-disabled={waiting}>
              {groupsTexts.add}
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
      onGone(groupsTexts.groupGone);
    } else if (lists?.tiles && !lists.tiles.some((tile) => tile.id === tileId)) {
      setMessage(groupsTexts.tileGone);
    } else if (current?.tiles.includes(tileId) !== granted) {
      // Without an answer to go by, no more can be said
      setMessage(tileRefusal(null));
    }
  }

  return (
    <details>
      <Summary>{groupsTexts.tiles}</Summary>
      <div className="mt-3 flex flex-col gap-3">
        {!tiles && <Message>{groupsTexts.tilesLoadFailed}</Message>}
        {tiles?.length === 0 && <p>{groupsTexts.noTiles}</p>}
        {tiles && tiles.length > 0 && (
          <fieldset className="min-w-0">
            <legend className="mb-2">
              <Hint as="span">{groupsTexts.tilesLegend(group.title)}</Hint>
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
                        {!tile.enabled && <Badge tone="danger">{groupsTexts.switchedOff}</Badge>}
                        {openTo(tile) && <Badge tone="accent">{openTo(tile)}</Badge>}
                        {!tile.on_panel && <Hint as="span">{groupsTexts.notOnPanel}</Hint>}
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
    return groupsTexts.openToPublic;
  }
  return tile.grants.includes("logged_in") ? groupsTexts.openToLoggedIn : null;
}

// Exported for tests, which have no server to list groups
export function GroupItem({
  group,
  users,
  tiles,
  onChanged,
  onGone,
}: GroupProps & Pick<TilesProps, "tiles" | "onChanged">) {
  const [renaming, setRenaming] = useState(false);
  // The Delete button while the question is open
  const [deleting, setDeleting] = useState<HTMLElement | null>(null);
  const { message, waiting, change } = useGroupChange(onChanged, onGone);
  const count = group.members.length;

  async function rename(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = event.currentTarget;
    const name = String(new FormData(form).get("name"));
    // The form closes, and a new name makes a new row
    const row = form.closest("li");
    focusWhenGone(form, () => [
      [...document.querySelectorAll<HTMLElement>("li[data-group]")]
        .find((other) => other.dataset.group === name)
        ?.querySelector('[role="group"] button'),
      row?.querySelector('[role="group"] button'),
    ]);
    if (await change(() => client.renameGroup(group.name, name), groupsTexts.renameFailed)) {
      setRenaming(false);
    }
  }

  return (
    <li tabIndex={-1} data-group={group.name} className="break-words">
      <Panel>
        <div className="flex flex-col gap-1">
          <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
            <p className="min-w-0 text-tile-title font-semibold">{group.title}</p>
            <Badge>{groupsTexts.memberCount(count)}</Badge>
          </div>
          <Hint>{group.name}</Hint>
        </div>
        <div
          role="group"
          aria-label={groupsTexts.actionsFor(group.name)}
          className="-mx-3 flex flex-wrap gap-2"
        >
          <Button
            variant="quiet"
            size="sm"
            aria-disabled={waiting}
            onClick={() => setRenaming(true)}
          >
            {groupsTexts.rename}
          </Button>
          <Button
            variant="quiet"
            size="sm"
            aria-disabled={waiting}
            onClick={(event) => setDeleting(event.currentTarget)}
          >
            {groupsTexts.delete}
          </Button>
        </div>
        {renaming && (
          <form onSubmit={rename} className="flex flex-wrap items-end gap-2">
            <FormField label={groupsTexts.newName}>
              <TextInput
                name="name"
                defaultValue={group.name}
                required
                autoCapitalize="none"
                autoFocus
              />
            </FormField>
            <Button type="submit" aria-disabled={waiting}>
              {groupsTexts.save}
            </Button>
            <Button variant="quiet" onClick={() => setRenaming(false)}>
              {groupsTexts.cancel}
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
            confirmLabel={groupsTexts.deleteGroup}
            destructive
            onCancel={() => setDeleting(null)}
            onConfirm={() => {
              const beside = rowsBeside(deleting);
              focusWhenGone(deleting, () => [
                ...beside,
                document.querySelector('input[name="name"]'),
              ]);
              setDeleting(null);
              void change(() => client.deleteGroup(group.name), groupsTexts.deleteFailed);
            }}
          >
            {groupsTexts.deleteQuestion(group.title)}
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
    <PageLayout title={groupsTexts.title} lead={groupsTexts.lead}>
      <CreateGroup onChanged={reload} onGone={setGone} />
      {failed && <Message>{groupsTexts.loadFailed}</Message>}
      {gone && (
        <Reveal>
          <Message>{gone}</Message>
        </Reveal>
      )}
      {answer?.groups.length === 0 && <p>{groupsTexts.noGroups}</p>}
      <ul aria-label={groupsTexts.title} className="flex flex-col gap-3">
        {answer &&
          byTitle(answer.groups).map((group) => (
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
