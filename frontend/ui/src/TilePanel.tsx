// The property panel of the edit view: the selected tile, switched on or off,
// and who was granted it. A change is saved at once, and `onChanged` then has
// the panel fetched again.

import { type AdminTile, type Grant } from "@skali/client";
import { Button, Message } from "@skali/kit";
import { useEffect, useState } from "react";
import { client } from "./client";
import { tileRefusal } from "./tileRefusals";

function grantName(grant: Grant): string {
  if (grant === "logged_in") {
    return "All logged-in users";
  }
  if (grant === "public") {
    return "The public";
  }
  return "group" in grant ? `Group: ${grant.group}` : `User: ${grant.user}`;
}

interface TilePanelProps {
  id: string;
  /** Grows with every change in the edit view: the tile is fetched again. */
  changes: number;
  onChanged: () => void;
  onClose: () => void;
}

export function TilePanel({ id, changes, onChanged, onClose }: TilePanelProps) {
  // Undefined until the server has answered
  const [tile, setTile] = useState<AdminTile | null>();
  const [failed, setFailed] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const [waiting, setWaiting] = useState(false);

  useEffect(() => {
    let current = true;
    client.listAdminTiles().then(
      (tiles) => {
        if (current) {
          setTile(tiles.find((entry) => entry.id === id) ?? null);
          setFailed(false);
          setWaiting(false);
        }
      },
      () => {
        if (current) {
          setFailed(true);
          setWaiting(false);
        }
      },
    );
    return () => {
      current = false;
    };
  }, [id, changes]);

  // On a narrow screen the panel lies over the grid, and Escape closes it
  useEffect(() => {
    function close(event: KeyboardEvent) {
      // In a dialog, Escape is the dialog's
      const inDialog = event.target instanceof Element && event.target.closest("dialog");
      // Narrower than Tailwind's `sm`
      if (event.key === "Escape" && !inDialog && window.matchMedia("(width < 40rem)").matches) {
        onClose();
      }
    }
    document.addEventListener("keydown", close);
    return () => document.removeEventListener("keydown", close);
  }, [onClose]);

  async function switchTile(enabled: boolean) {
    setMessage(null);
    setWaiting(true);
    // Shown at once; the fetch that follows has the last word
    setTile((shown) => shown && { ...shown, enabled });
    try {
      await client.changeTile(id, { enabled });
    } catch (error) {
      setMessage(tileRefusal(error));
    } finally {
      // After a refusal too: what is shown may be why. The switch stays
      // disabled until the tile has been fetched again
      onChanged();
    }
  }

  return (
    // On a narrow screen it lies over the grid, else it stands beside it; both
    // times below the menu bar, which is 4rem high
    <aside
      aria-label="Tile properties"
      className="fixed top-16 right-0 bottom-0 z-10 flex w-72 shrink-0 flex-col gap-4 overflow-y-auto surface-light border border-text/15 p-4 shadow-lg sm:sticky sm:top-20 sm:max-h-[calc(100vh-6rem)] sm:rounded-2xl sm:shadow-none"
    >
      <div className="flex items-start justify-between gap-2">
        <h2 className="min-w-0 text-lg font-semibold break-words">{tile?.title ?? id}</h2>
        <Button variant="outline" onClick={onClose}>
          Close
        </Button>
      </div>
      {message && <Message>{message}</Message>}
      {failed && <Message>The tile's settings could not be loaded.</Message>}
      {tile === null && <p>That tile no longer exists.</p>}
      {tile && (
        <>
          <label className="flex cursor-pointer items-center gap-2 font-semibold">
            <input
              type="checkbox"
              role="switch"
              checked={tile.enabled}
              disabled={waiting}
              onChange={(event) => void switchTile(event.target.checked)}
              className="size-4 accent-primary"
            />
            Switched on
          </label>
          <dl className="flex flex-col gap-2">
            <div>
              <dt className="font-semibold">Permission</dt>
              <dd className="break-words">{tile.permission ?? "None"}</dd>
            </div>
            <div>
              <dt className="font-semibold">Granted to</dt>
              {tile.grants.length === 0 && <dd>Nobody</dd>}
              {tile.grants.map((grant) => (
                <dd key={grantName(grant)} className="break-words">
                  {grantName(grant)}
                </dd>
              ))}
              <dd className="text-sm text-text/70">
                Grants are changed with the skali admin command.
              </dd>
            </div>
          </dl>
        </>
      )}
    </aside>
  );
}
