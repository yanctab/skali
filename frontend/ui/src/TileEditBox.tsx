// The edit box of the edit view, on its tile: the tile switched on or off, and
// who may use it. A change is saved at once and shown only as the server then
// has it; `onChanged` has the panel fetched again.

import {
  ApiError,
  type AdminTile,
  type Grant,
  type Group,
  type UserStatus,
  type UserSummary,
} from "@skali/client";
import {
  Badge,
  Button,
  Checkbox,
  FormField,
  Hint,
  Message,
  Note,
  Popover,
  Switch,
  TextInput,
} from "@skali/kit";
import { useEffect, useRef, useState, type RefObject } from "react";
import { client } from "./client";
import { byTitle } from "./groupMembers";
import { groupsTexts } from "./texts/groups";
import { panelTexts } from "./texts/panel";
import { tileAccessTexts } from "./texts/tileAccess";
import { tileGone, tileRefusal } from "./tileRefusals";
import { queryUsers } from "./userQuery";
import { userGone } from "./userRefusals";

/** How many matches of a search are offered at once. */
const offered = 8;

/** Said of a granted user whose account cannot be used, as on the Users page. */
const unusable: Partial<Record<UserStatus, () => string>> = {
  disabled: () => panelTexts.whileDisabled,
  invited: () => panelTexts.untilPassword,
};

/** A matching user's status, where it is not the usual one. */
const marks: Partial<Record<UserStatus, () => string>> = {
  registered: () => panelTexts.registered,
  invited: () => panelTexts.invited,
  disabled: () => panelTexts.disabled,
};

/** What the box has read. The last two are null if they could not be read. */
interface Answer {
  /** Null when the build has no such tile. */
  tile: AdminTile | null;
  groups: Group[] | null;
  users: UserSummary[] | null;
}

function grantedUser(grant: Grant): number[] {
  return typeof grant === "object" && "user" in grant ? [grant.user] : [];
}

function holds(tile: AdminTile, grant: Grant): boolean {
  return tile.grants.some((held) => JSON.stringify(held) === JSON.stringify(grant));
}

/** What opening the Weekend post tile to everyone gives away: its mail list. */
export function MailListWarning({ tile }: { tile: AdminTile }) {
  if (tile.id !== "weekend-post" || !(holds(tile, "logged_in") || holds(tile, "public"))) {
    return null;
  }
  return <Note tone="warning">{tileAccessTexts.mailList}</Note>;
}

interface TileSettingsProps {
  tile: AdminTile;
  /** Null when they could not be read, as for the users. */
  groups: Group[] | null;
  users: UserSummary[] | null;
  /** What is searched for among the users. */
  wanted: string;
  /** True while a change is on its way. */
  waiting: boolean;
  onWanted: (wanted: string) => void;
  /** False when the change was refused or failed. */
  onSet: (grant: Grant, granted: boolean) => Promise<boolean>;
  onSwitch: (enabled: boolean) => void;
}

/** What the box shows once the tile is read: its switch and who may use it. */
export function TileSettings(props: TileSettingsProps) {
  const { tile, groups, users, wanted, waiting, onWanted, onSet, onSwitch } = props;
  const search = useRef<HTMLInputElement>(null);
  const userList = useRef<HTMLFieldSetElement>(null);

  /** A box ticked when the tile has the grant. */
  function tick(tile: AdminTile, grant: Grant, label: string) {
    // Not `disabled`, which would take the keyboard focus off the box
    return (
      <Checkbox
        label={label}
        checked={holds(tile, grant)}
        aria-disabled={waiting}
        onChange={(event) => void onSet(grant, event.target.checked)}
      />
    );
  }

  function groupBoxes(tile: AdminTile, groups: Group[] | null) {
    return (
      <fieldset className="flex min-w-0 flex-col gap-2">
        <legend className="mb-2 font-semibold">{panelTexts.groups}</legend>
        {!groups && <Message>{panelTexts.groupsUnread}</Message>}
        {groups?.length === 0 && <p>{panelTexts.noGroups}</p>}
        {groups &&
          byTitle(groups).map((group) => (
            <div key={group.name}>{tick(tile, { group: group.name }, group.title)}</div>
          ))}
      </fieldset>
    );
  }

  /** The users with a grant of their own, and the search that adds one. */
  function singleUsers(tile: AdminTile, users: UserSummary[] | null) {
    const granted = tile.grants.flatMap(grantedUser);
    const matches =
      users && wanted.trim() !== ""
        ? queryUsers(users, { search: wanted }).filter((user) => !granted.includes(user.id))
        : null;

    async function add(user: UserSummary) {
      // The result goes away, and with it the focus it had
      search.current!.focus({ preventScroll: true });
      if (await onSet({ user: user.id }, true)) {
        onWanted("");
      }
    }

    function remove(user: number) {
      // As above, for the button
      userList.current!.focus({ preventScroll: true });
      void onSet({ user }, false);
    }

    return (
      <fieldset ref={userList} tabIndex={-1} className="flex min-w-0 flex-col gap-2">
        <legend className="mb-2 font-semibold">{panelTexts.singleUsers}</legend>
        {!users && <Message>{panelTexts.usersUnread}</Message>}
        {granted.length === 0 && <p>{panelTexts.noDirectUser}</p>}
        <ul aria-label={panelTexts.usersGiven(tile.title)} className="flex flex-col gap-2">
          {granted.map((id) => {
            const user = users?.find((other) => other.id === id);
            // A deleted account is not listed any more
            const name =
              user?.display_name ?? (users ? panelTexts.deletedAccount : panelTexts.userNumber(id));
            return (
              <li key={id} className="flex items-center justify-between gap-2">
                <div className="min-w-0 break-words">
                  <p>{name}</p>
                  {user && <Hint>{user.email}</Hint>}
                  {user && unusable[user.status] && (
                    <Hint>
                      {unusable[user.status]!()} {panelTexts.publicOnly}
                    </Hint>
                  )}
                </div>
                <Button
                  variant="quiet"
                  aria-label={panelTexts.removeUser(user?.email ?? user?.display_name ?? name)}
                  aria-disabled={waiting}
                  onClick={() => remove(id)}
                >
                  {panelTexts.remove}
                </Button>
              </li>
            );
          })}
        </ul>
        {users && (
          <FormField label={panelTexts.addUser}>
            <TextInput
              ref={search}
              type="search"
              placeholder={panelTexts.nameOrEmail}
              autoComplete="off"
              value={wanted}
              onChange={(event) => onWanted(event.target.value)}
            />
          </FormField>
        )}
        {matches && (
          <ul aria-label={panelTexts.matchingUsers} className="flex flex-col gap-1">
            {matches.slice(0, offered).map((user) => (
              // A column, so that the button is as wide as the list
              <li key={user.id} className="flex flex-col wrap-anywhere">
                <Button
                  variant="secondary"
                  size="sm"
                  aria-label={panelTexts.addNamed(
                    user.email ? `${user.display_name} (${user.email})` : user.display_name,
                  )}
                  aria-disabled={waiting}
                  onClick={() => void add(user)}
                >
                  {user.display_name}
                  {user.email && ` (${user.email})`}
                  {marks[user.status] && `, ${marks[user.status]!()}`}
                </Button>
              </li>
            ))}
          </ul>
        )}
        <Hint as="div" role="status">
          {matches?.length === 0 && <p>{panelTexts.noOtherMatch}</p>}
          {matches && matches.length > offered && (
            <p>{panelTexts.moreMatch(matches.length - offered)}</p>
          )}
        </Hint>
      </fieldset>
    );
  }

  // A public grant only counts for a tile whose rule is public
  const publicAllowed = tile.rule?.kind === "public";
  return (
    <>
      <Switch
        label={<span className="font-semibold">{panelTexts.switchedOn}</span>}
        checked={tile.enabled}
        aria-disabled={waiting}
        onChange={(event) => onSwitch(event.target.checked)}
      />
      {!tile.enabled && (
        <Hint>
          <Badge tone="danger">{panelTexts.switchedOff}</Badge> {panelTexts.nobody}
        </Hint>
      )}
      {tile.grants.length === 0 && <Hint>{panelTexts.noGrant}</Hint>}
      {groupBoxes(tile, groups)}
      {singleUsers(tile, users)}
      <fieldset className="flex min-w-0 flex-col gap-2">
        <legend className="mb-2 font-semibold">{panelTexts.everyoneHeading}</legend>
        {tick(tile, "logged_in", panelTexts.allLoggedIn)}
        {publicAllowed && tick(tile, "public", panelTexts.thePublic)}
        {publicAllowed && holds(tile, "public") && <Hint>{panelTexts.publicIncludes}</Hint>}
        <MailListWarning tile={tile} />
      </fieldset>
    </>
  );
}

interface TileEditBoxProps {
  id: string;
  title: string;
  /** The tile's button: a click on it is not outside the box, and focus returns to it. */
  anchor: RefObject<HTMLButtonElement | null>;
  /** Grows with every change in the edit view: the box is read again. */
  changes: number;
  onChanged: () => void;
  /** The tile turned out not to exist, which only the page can go on saying. */
  onGone: () => void;
  onClose: () => void;
}

export function TileEditBox(props: TileEditBoxProps) {
  const { id, title, anchor, changes, onChanged, onGone, onClose } = props;
  const box = useRef<HTMLDivElement>(null);
  // Null until the server has answered
  const [answer, setAnswer] = useState<Answer | null>(null);
  const [failed, setFailed] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const [waiting, setWaiting] = useState(false);
  const [wanted, setWanted] = useState("");
  // An answer to an earlier question is not shown over a later one's
  const asked = useRef(0);

  async function load(): Promise<Answer | undefined> {
    const question = ++asked.current;
    try {
      const [tiles, groups, users] = await Promise.all([
        client.listAdminTiles(),
        client.listGroups().catch(() => null),
        client.listUsers().catch(() => null),
      ]);
      const now = { tile: tiles.find((tile) => tile.id === id) ?? null, groups, users };
      if (question === asked.current) {
        setAnswer(now);
        setFailed(false);
      }
      return now;
    } catch {
      if (question === asked.current) {
        setFailed(true);
      }
    }
  }

  useEffect(() => {
    void load();
  }, [changes]);

  useEffect(() => {
    box.current!.focus({ preventScroll: true });
  }, []);

  // Brought into the window when it opens, and again once it has its full
  // height; a change later leaves the scroll position alone
  const answered = answer !== null;
  useEffect(() => {
    box.current!.scrollIntoView({ block: "nearest" });
  }, [answered]);

  // Not a modal dialog: Escape and a click outside close it
  useEffect(() => {
    // A drag that starts in the box and ends outside it is not a click outside
    let startedInside = false;
    function pressed(event: PointerEvent) {
      startedInside = box.current!.contains(event.target as Node);
    }
    function clicked(event: MouseEvent) {
      const target = event.target as Element;
      const inside = startedInside || box.current!.contains(target);
      startedInside = false;
      if (inside || anchor.current?.contains(target)) {
        return;
      }
      // Another control keeps the focus it was given by the click
      if (!target.closest("a, button, input, select, textarea, label, summary")) {
        anchor.current?.focus({ preventScroll: true });
      }
      onClose();
    }
    function key(event: KeyboardEvent) {
      if (event.key === "Escape" && !event.defaultPrevented) {
        anchor.current?.focus();
        onClose();
      }
    }
    document.addEventListener("pointerdown", pressed, true);
    // Before the click is handled, while what was clicked is still in place
    document.addEventListener("click", clicked, true);
    document.addEventListener("keydown", key);
    return () => {
      document.removeEventListener("pointerdown", pressed, true);
      document.removeEventListener("click", clicked, true);
      document.removeEventListener("keydown", key);
    };
  }, [anchor, onClose]);

  /**
   * One change at a time. False when it was refused or failed. `grant` is what
   * a change of access is about.
   */
  async function change(
    call: () => Promise<void>,
    grant?: { to: Grant; granted: boolean },
  ): Promise<boolean> {
    if (waiting) {
      return false;
    }
    setMessage(null);
    setWaiting(true);
    let refused: { error: unknown } | null = null;
    try {
      await call();
    } catch (error) {
      refused = { error };
    }
    // The controls show only what the server has
    const now = await load();
    onChanged();
    if (refused) {
      explain(refused.error, grant, now);
    }
    setWaiting(false);
    return refused === null;
  }

  /**
   * The server's 404 does not tell whether the tile, the group, the user or the
   * grant is missing, so what was read after it has to.
   */
  function explain(error: unknown, grant?: { to: Grant; granted: boolean }, now?: Answer) {
    if (!(error instanceof ApiError && error.status === 404) || !grant) {
      setMessage(tileRefusal(error));
      return;
    }
    const { to, granted } = grant;
    if (now && !now.tile) {
      onGone();
    } else if (
      typeof to === "object" &&
      "group" in to &&
      now?.groups &&
      !now.groups.some((group) => group.name === to.group)
    ) {
      setMessage(groupsTexts.groupGone);
    } else if (
      now?.users &&
      grantedUser(to).some((id) => !now.users!.some((user) => user.id === id))
    ) {
      setMessage(userGone());
    } else if (!now?.tile || holds(now.tile, to) !== granted) {
      // Without an answer to go by, no more can be said
      setMessage(tileRefusal(null));
    }
  }

  function set(to: Grant, granted: boolean) {
    return change(() => (granted ? client.grantTile(id, to) : client.revokeTile(id, to)), {
      to,
      granted,
    });
  }

  return (
    <Popover
      ref={box}
      title={title}
      notices={
        <>
          {message && <Message>{message}</Message>}
          {failed && <Message>{panelTexts.settingsUnread}</Message>}
        </>
      }
    >
      {!answer && !failed && <p>{panelTexts.loading}</p>}
      {answer?.tile === null && <p>{tileGone()}</p>}
      {answer?.tile && (
        <TileSettings
          tile={answer.tile}
          groups={answer.groups}
          users={answer.users}
          wanted={wanted}
          waiting={waiting}
          onWanted={setWanted}
          onSet={set}
          onSwitch={(enabled) => void change(() => client.changeTile(id, { enabled }))}
        />
      )}
    </Popover>
  );
}
