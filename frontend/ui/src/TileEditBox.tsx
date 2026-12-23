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
import { Button, FormField, Message, TextInput } from "@skali/kit";
import { useEffect, useId, useRef, useState, type RefObject } from "react";
import { client } from "./client";
import { groupGone } from "./groupRefusals";
import { tileRefusal } from "./tileRefusals";
import { queryUsers } from "./userQuery";
import { userGone } from "./userRefusals";

/** How many matches of a search are offered at once. */
const offered = 8;

/** Said of a granted user whose account cannot be used, as on the Users page. */
const unusable: Partial<Record<UserStatus, string>> = {
  disabled: "They cannot log in while the account is disabled.",
  invited: "They cannot log in until they have set a password.",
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
  const heading = useId();
  const box = useRef<HTMLDivElement>(null);
  const search = useRef<HTMLInputElement>(null);
  const userList = useRef<HTMLFieldSetElement>(null);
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
      setMessage(groupGone);
    } else if (
      now?.users &&
      grantedUser(to).some((id) => !now.users!.some((user) => user.id === id))
    ) {
      setMessage(userGone);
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

  /** A box ticked when the tile has the grant. */
  function tick(tile: AdminTile, grant: Grant, label: string) {
    return (
      <label className="flex items-start gap-2">
        {/* Not `disabled`, which would take the keyboard focus off the box */}
        <input
          type="checkbox"
          className="mt-1 size-4 shrink-0 accent-primary aria-disabled:opacity-50"
          checked={holds(tile, grant)}
          aria-disabled={waiting}
          onChange={(event) => void set(grant, event.target.checked)}
        />
        <span className="min-w-0 break-words">{label}</span>
      </label>
    );
  }

  function groupBoxes(tile: AdminTile, groups: Group[] | null) {
    return (
      <fieldset className="flex min-w-0 flex-col gap-2">
        <legend className="mb-2 font-semibold">Groups</legend>
        {!groups && <Message>The groups could not be loaded.</Message>}
        {groups?.length === 0 && <p>No groups yet.</p>}
        {groups?.map((group) => (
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
      if (await set({ user: user.id }, true)) {
        setWanted("");
      }
    }

    function remove(user: number) {
      // As above, for the button
      userList.current!.focus({ preventScroll: true });
      void set({ user }, false);
    }

    return (
      <fieldset ref={userList} tabIndex={-1} className="flex min-w-0 flex-col gap-2">
        <legend className="mb-2 font-semibold">Single users</legend>
        {!users && <Message>The users could not be loaded.</Message>}
        {granted.length === 0 && <p>No user has it directly.</p>}
        <ul aria-label={`Users given ${tile.title}`} className="flex flex-col gap-2">
          {granted.map((id) => {
            const user = users?.find((other) => other.id === id);
            // A deleted account is not listed any more
            const name = user?.display_name ?? (users ? "Deleted account" : `User ${id}`);
            return (
              <li key={id} className="flex items-center justify-between gap-2">
                <div className="min-w-0 break-words">
                  <p>{name}</p>
                  {user && <p className="text-sm text-text/70">{user.email}</p>}
                  {user && unusable[user.status] && (
                    <p className="text-sm text-text/70">
                      {unusable[user.status]} For now only public tiles are open to them.
                    </p>
                  )}
                </div>
                <Button
                  variant="outline"
                  aria-label={`Remove ${user?.email ?? name}`}
                  aria-disabled={waiting}
                  onClick={() => remove(id)}
                >
                  Remove
                </Button>
              </li>
            );
          })}
        </ul>
        {users && (
          <FormField label="Add a user">
            <TextInput
              ref={search}
              type="search"
              placeholder="Name or email"
              autoComplete="off"
              value={wanted}
              onChange={(event) => setWanted(event.target.value)}
            />
          </FormField>
        )}
        {matches && (
          <ul aria-label="Matching users" className="flex flex-col gap-1">
            {matches.slice(0, offered).map((user) => (
              <li key={user.id}>
                <button
                  type="button"
                  aria-label={`Add ${user.display_name} (${user.email})`}
                  aria-disabled={waiting}
                  onClick={() => void add(user)}
                  className="w-full cursor-pointer rounded-md border border-text/30 px-3 py-2 text-left break-words aria-disabled:opacity-50"
                >
                  {user.display_name} ({user.email}){user.status !== "active" && `, ${user.status}`}
                </button>
              </li>
            ))}
          </ul>
        )}
        <div role="status" className="text-sm text-text/70">
          {matches?.length === 0 && <p>No other user matches.</p>}
          {matches && matches.length > offered && (
            <p>{matches.length - offered} more match. Type more to narrow the list.</p>
          )}
        </div>
      </fieldset>
    );
  }

  function contents(tile: AdminTile, { groups, users }: Answer) {
    // A public grant only counts for a tile whose rule is public
    const publicAllowed = tile.rule?.kind === "public";
    return (
      <>
        <label className="flex cursor-pointer items-center gap-2 font-semibold">
          <input
            type="checkbox"
            role="switch"
            checked={tile.enabled}
            aria-disabled={waiting}
            onChange={(event) => {
              const enabled = event.target.checked;
              void change(() => client.changeTile(id, { enabled }));
            }}
            className="size-4 accent-primary aria-disabled:opacity-50"
          />
          Switched on
        </label>
        {!tile.enabled && <p className="text-sm text-text/70">Switched off: nobody can use it.</p>}
        {tile.grants.length === 0 && (
          <p className="text-sm text-text/70">No grant yet: only admins may use it.</p>
        )}
        {groupBoxes(tile, groups)}
        {singleUsers(tile, users)}
        <fieldset className="flex min-w-0 flex-col gap-2">
          <legend className="mb-2 font-semibold">Everyone</legend>
          {tick(tile, "logged_in", "All logged-in users")}
          {publicAllowed && tick(tile, "public", "The public: anyone, without logging in")}
          {publicAllowed && holds(tile, "public") && (
            <p className="text-sm text-text/70">
              The public includes logged-in users: they may use this tile whether or not they are
              ticked.
            </p>
          )}
        </fieldset>
      </>
    );
  }

  return (
    // As wide as the tile, so that it never leaves the window sideways. Above
    // the cards, below the menu bar
    <div
      ref={box}
      role="dialog"
      aria-labelledby={heading}
      tabIndex={-1}
      className="absolute inset-x-0 top-full z-10 mt-2 flex max-h-[clamp(16rem,calc(100dvh-16rem),32rem)] scroll-pt-24 flex-col gap-4 overflow-y-auto overscroll-contain surface-light rounded-2xl border border-text/15 px-4 pb-4 shadow-lg focus-visible:outline-accent"
    >
      <div className="sticky top-0 flex flex-col gap-2 bg-surface pt-4">
        <h2 id={heading} className="text-lg font-semibold break-words">
          {title}
        </h2>
        {message && <Message>{message}</Message>}
        {failed && <Message>The tile's settings could not be loaded.</Message>}
      </div>
      {!answer && !failed && <p>Loading.</p>}
      {answer?.tile === null && <p>That tile no longer exists.</p>}
      {answer?.tile && contents(answer.tile, answer)}
    </div>
  );
}
