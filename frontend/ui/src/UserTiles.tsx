import {
  ApiError,
  type AdminTile,
  type Grant,
  type Group,
  type TileReason,
  type UserSummary,
  type UserTileList,
} from "@skali/client";
import { Badge, Button, FormField, Message, Select } from "@skali/kit";
import { useEffect, useRef, useState, type FormEvent } from "react";
import { client } from "./client";
import { notOnPanel } from "./tileMarks";
import { tileRefusal } from "./tileRefusals";
import { userGone } from "./userRefusals";

function reasonText(reason: TileReason, groups: Group[]): string {
  if (reason === "direct") {
    return "Direct grant";
  }
  if (reason === "logged_in") {
    return "All logged-in users";
  }
  if (reason === "public") {
    return "The public";
  }
  return `Group: ${groups.find((group) => group.name === reason.group)?.title ?? reason.group}`;
}

/** A tile to choose, with what is worth knowing before giving it. */
function tileOption(tile: AdminTile): string {
  const marks = [!tile.enabled && "switched off", !tile.on_panel && "not on the panel"].filter(
    Boolean,
  );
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
        onGone(userGone);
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
        setMessage("That tile no longer exists.");
      } else if (tiles) {
        setMessage("That direct grant was already removed.");
      }
    }
    setWaiting(false);
    return refused === null;
  }

  async function add(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const element = event.currentTarget;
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
      <summary className="cursor-pointer font-semibold">Manage tiles</summary>
      <div className="mt-3 flex flex-col gap-3">
        {failed && <Message>The tiles could not be loaded. Close and open to try again.</Message>}
        {!failed && !answer && <p>Loading the tiles.</p>}
        {!failed && answer && (
          <>
            {answer.held.admin && (
              <p>
                As an admin they may use every tile that is switched on, without a grant. Listed
                here is only what is also granted to them.
              </p>
            )}
            {user.status !== "active" && (
              <p>
                {user.status === "disabled"
                  ? "They cannot log in while the account is disabled."
                  : "They cannot log in until they have set a password."}{" "}
                For now only public tiles are open to them.
              </p>
            )}
            {answer.held.tiles.length === 0 && <p>No grant gives them a tile.</p>}
            <ul aria-label={`Tiles of ${user.email}`} className="flex flex-col gap-2">
              {answer.held.tiles.map((tile) => (
                <li key={tile.id} className="flex flex-wrap items-center justify-between gap-2">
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
                    {!tile.enabled && (
                      <p className="text-sm text-muted">Switched off: nobody can use it.</p>
                    )}
                    {!tile.on_panel && <p className="text-sm text-muted">{notOnPanel}</p>}
                  </div>
                  {tile.reasons.includes("direct") && (
                    <Button
                      variant="quiet"
                      size="sm"
                      aria-label={`Remove the direct grant of ${tile.title} from ${user.email}`}
                      disabled={waiting}
                      onClick={() => void change(tile.id, "revoke")}
                    >
                      Remove
                    </Button>
                  )}
                </li>
              ))}
            </ul>
            {others && others.length > 0 && (
              <form onSubmit={add} className="flex flex-col gap-2 sm:flex-row sm:items-end">
                <FormField label="Give a tile directly">
                  <Select name="tile" required defaultValue="">
                    <option value="">Choose a tile</option>
                    {others.map((tile) => (
                      <option key={tile.id} value={tile.id}>
                        {tileOption(tile)}
                      </option>
                    ))}
                  </Select>
                </FormField>
                <Button type="submit" disabled={waiting}>
                  Add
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
