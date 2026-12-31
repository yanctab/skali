import {
  ApiError,
  type AdminTile,
  type Grant,
  type Group,
  type TileReason,
  type UserStatus,
  type UserSummary,
  type UserTileList,
} from "@skali/client";
import {
  Badge,
  Button,
  FormField,
  Hint,
  Message,
  Select,
  Summary,
  focusWhenGone,
  rowsBeside,
} from "@skali/kit";
import { useEffect, useRef, useState, type FormEvent } from "react";
import { client } from "./client";
import { groupsTexts } from "./texts/groups";
import { usersTexts } from "./texts/users";
import { tileRefusal } from "./tileRefusals";
import { who } from "./userQuery";
import { userGone } from "./userRefusals";

function reasonText(reason: TileReason, groups: Group[]): string {
  if (reason === "direct") {
    return usersTexts.directGrant;
  }
  if (reason === "logged_in") {
    return usersTexts.loggedInUsers;
  }
  if (reason === "public") {
    return usersTexts.thePublic;
  }
  return usersTexts.throughGroup(
    groups.find((group) => group.name === reason.group)?.title ?? reason.group,
  );
}

/** Why an account that is not active cannot log in. */
function cannotLogIn(status: UserStatus): string {
  if (status === "disabled") {
    return usersTexts.whileDisabled;
  }
  return status === "registered" ? usersTexts.untilAddress : usersTexts.untilPassword;
}

/** A tile to choose, with what is worth knowing before giving it. */
function tileOption(tile: AdminTile): string {
  const marks = [
    !tile.enabled && usersTexts.switchedOffMark,
    !tile.on_panel && usersTexts.notOnPanelMark,
  ].filter(Boolean);
  return marks.length > 0 ? `${tile.title} (${marks.join(", ")})` : tile.title;
}

interface UserTilesProps {
  /** A new object after each reload of the page: the tiles are then read again. */
  user: UserSummary;
  /** Every group, to title the ones that give a tile. */
  groups: Group[];
  /** Reads the page anew, which takes away the row of a user who is gone. */
  onChanged: () => Promise<unknown>;
  onGone: (message: string | null) => void;
}

/**
 * The tiles one account has and why, with adding and removing direct grants.
 * They are read when the section is open, not with the list of users.
 */
export function UserTiles({ user, groups, onChanged, onGone }: UserTilesProps) {
  const [open, setOpen] = useState(false);
  // Null until the server has answered. `all` is every tile of the build
  const [answer, setAnswer] = useState<{ held: UserTileList; all: AdminTile[] } | null>(null);
  const [failed, setFailed] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const [waiting, setWaiting] = useState(false);
  // An answer to an earlier question is not shown over a later one's
  const asked = useRef(0);

  async function load() {
    const question = ++asked.current;
    try {
      const [held, all] = await Promise.all([client.userTiles(user.id), client.listAdminTiles()]);
      if (question === asked.current) {
        setAnswer({ held, all });
        setFailed(false);
      }
      return all;
    } catch (error) {
      if (error instanceof ApiError && error.status === 404) {
        onGone(userGone());
        void onChanged();
      } else if (question === asked.current) {
        setFailed(true);
      }
    }
  }

  useEffect(() => {
    if (open) {
      void load();
    }
  }, [open, user]);

  /** False when the change was refused or failed. */
  async function change(tileId: string, grant: "grant" | "revoke"): Promise<boolean> {
    setMessage(null);
    onGone(null);
    setWaiting(true);
    const direct: Grant = { user: user.id };
    let refused: { error: unknown } | null = null;
    try {
      await (grant === "grant"
        ? client.grantTile(tileId, direct)
        : client.revokeTile(tileId, direct));
    } catch (error) {
      refused = { error };
    }
    // The buttons wait for the list too, so that they never offer what was just done
    const tiles = await load();
    if (refused) {
      // A 404 is about the user, the tile or the grant; which one, the new
      // lists tell. For a user who is gone there are none, and `load` has said so
      if (!(refused.error instanceof ApiError && refused.error.status === 404)) {
        setMessage(tileRefusal(refused.error));
      } else if (tiles && !tiles.some((tile) => tile.id === tileId)) {
        setMessage(usersTexts.tileGone);
      } else if (tiles) {
        setMessage(usersTexts.grantGone);
      }
    }
    setWaiting(false);
    return refused === null;
  }

  async function add(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const element = event.currentTarget;
    // The form goes with the last tile to give
    const section = element.closest("details");
    focusWhenGone(element, () => [section?.querySelector("summary")]);
    if (await change(String(new FormData(element).get("tile")), "grant")) {
      element.reset();
    }
  }

  const others = answer?.all.filter(
    (tile) =>
      !answer.held.tiles.some((held) => held.id === tile.id && held.reasons.includes("direct")),
  );

  return (
    <details onToggle={(event) => setOpen(event.currentTarget.open)}>
      <Summary>{usersTexts.manageTiles}</Summary>
      <div className="mt-3 flex flex-col gap-3">
        {failed && <Message>{usersTexts.tilesFailed}</Message>}
        {!failed && !answer && <p>{usersTexts.tilesLoading}</p>}
        {!failed && answer && (
          <>
            {answer.held.admin && <p>{usersTexts.asAdmin}</p>}
            {user.status !== "active" && (
              <p>
                {cannotLogIn(user.status)} {usersTexts.publicOnly}
              </p>
            )}
            {answer.held.tiles.length === 0 && <p>{usersTexts.noGrant}</p>}
            <ul aria-label={usersTexts.tilesOf(who(user))} className="flex flex-col gap-2">
              {answer.held.tiles.map((tile) => (
                <li
                  key={tile.id}
                  tabIndex={-1}
                  className="flex flex-wrap items-center justify-between gap-2"
                >
                  <div className="min-w-0">
                    <p>{tile.title}</p>
                    <p className="flex flex-wrap gap-1">
                      {tile.reasons.map((reason) => {
                        const text = reasonText(reason, groups);
                        return (
                          // A direct grant is the one that can be removed here
                          <Badge key={text} tone={reason === "direct" ? "primary" : "neutral"}>
                            {text}
                          </Badge>
                        );
                      })}
                    </p>
                    {!tile.enabled && <Hint>{usersTexts.switchedOffHint}</Hint>}
                    {!tile.on_panel && <Hint>{groupsTexts.notOnPanel}</Hint>}
                  </div>
                  {tile.reasons.includes("direct") && (
                    <Button
                      variant="quiet"
                      size="sm"
                      aria-label={usersTexts.removeGrant(tile.title, who(user))}
                      aria-disabled={waiting}
                      onClick={(event) => {
                        const from = event.currentTarget;
                        // A tile also held another way keeps its row
                        const row = from.closest("li");
                        const beside = rowsBeside(from);
                        const section = from.closest("details");
                        focusWhenGone(from, () => [
                          row,
                          ...beside,
                          section?.querySelector("summary"),
                        ]);
                        void change(tile.id, "revoke");
                      }}
                    >
                      {usersTexts.remove}
                    </Button>
                  )}
                </li>
              ))}
            </ul>
            {others && others.length > 0 && (
              <form onSubmit={add} className="flex flex-col gap-2 sm:flex-row sm:items-end">
                <FormField label={usersTexts.giveTile}>
                  <Select name="tile" required defaultValue="">
                    <option value="">{usersTexts.chooseTile}</option>
                    {others.map((tile) => (
                      <option key={tile.id} value={tile.id}>
                        {tileOption(tile)}
                      </option>
                    ))}
                  </Select>
                </FormField>
                <Button type="submit" aria-disabled={waiting}>
                  {usersTexts.add}
                </Button>
              </form>
            )}
          </>
        )}
        {message && <Message>{message}</Message>}
      </div>
    </details>
  );
}
