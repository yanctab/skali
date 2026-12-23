// The property panel of the edit view: the settings of the selected tile. Each
// change is saved at once, and `onChanged` then has the panel fetched again.

import {
  type AdminTile,
  type Grant,
  type PanelSection,
  type TileChange,
  type Visibility,
} from "@skali/client";
import { Button, FormField, Message } from "@skali/kit";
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

const visibilities: [Visibility, string][] = [
  ["locked", "Locked"],
  ["hidden", "Hidden"],
];

/** Moves a tile one step up (-1) or down (1) within its section. */
async function move(id: string, step: -1 | 1): Promise<void> {
  // Both are asked for now: what is on screen may be from before the last move
  const [panel, tiles] = await Promise.all([client.panel(), client.listAdminTiles()]);
  // The neighbour is the one the panel shows: it leaves out what is hidden from the admin
  const shown = panel.sections.find((section) => section.tiles.some((tile) => tile.id === id));
  const neighbour = shown?.tiles[shown.tiles.findIndex((tile) => tile.id === id) + step];
  const section = tiles.find((tile) => tile.id === id)?.section;
  // In build order, as the admin list has them
  const members = tiles.filter((tile) => tile.section === section);
  // Without any position, the server numbers them in build order on the first change
  const unplaced = members.every((tile) => tile.position === null);
  const placed = members.map((tile, place) => ({
    id: tile.id,
    position: unplaced ? place : tile.position,
  }));
  // The panel's order: by position, those without one last, else in build order
  const order = [...placed].sort(
    (a, b) => (a.position ?? Infinity) - (b.position ?? Infinity) || 0,
  );
  const from = order.findIndex((tile) => tile.id === id);
  const to = order.findIndex((tile) => tile.id === neighbour?.id);
  const moved = order[from];
  const other = order[to];
  if (moved === undefined || other === undefined) {
    return;
  }
  if (moved.position !== null && other.position !== null && moved.position !== other.position) {
    await client.changeTile(moved.id, { position: other.position });
    await client.changeTile(other.id, { position: moved.position });
    return;
  }
  // Two positions cannot be swapped when one is missing or they are equal: all are numbered anew
  order[from] = other;
  order[to] = moved;
  for (const [position, tile] of order.entries()) {
    if (tile.position !== position) {
      await client.changeTile(tile.id, { position });
    }
  }
}

interface TilePanelProps {
  id: string;
  /** The panel's sections; the leading one, without an id, is "no section". */
  sections: PanelSection[];
  /** No tile is above this one in its section. */
  first: boolean;
  /** No tile is below this one in its section. */
  last: boolean;
  /** Grows with every change in the edit view: the tile is fetched again. */
  changes: number;
  onChanged: () => void;
  onClose: () => void;
}

export function TilePanel({
  id,
  sections,
  first,
  last,
  changes,
  onChanged,
  onClose,
}: TilePanelProps) {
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

  async function change(make: () => Promise<void>) {
    setMessage(null);
    setWaiting(true);
    try {
      await make();
    } catch (error) {
      setMessage(tileRefusal(error));
    } finally {
      // After a refusal too: what is shown may be why. The controls stay
      // disabled until the tile has been fetched again
      onChanged();
    }
  }

  function set(wanted: TileChange) {
    // Shown at once; the fetch that follows has the last word
    setTile(
      (shown) =>
        shown && {
          ...shown,
          ...wanted,
          visibility_overridden: wanted.visibility !== undefined || shown.visibility_overridden,
        },
    );
    void change(() => client.changeTile(id, wanted));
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
              onChange={(event) => set({ enabled: event.target.checked })}
              className="size-4 accent-primary"
            />
            Switched on
          </label>
          <FormField label="Section">
            <select
              value={tile.section ?? ""}
              disabled={waiting}
              onChange={(event) => {
                const { value } = event.target;
                set({ section: value === "" ? null : Number(value) });
              }}
              className="rounded-md border border-text/30 bg-surface px-3 py-2"
            >
              <option value="">No section</option>
              {sections.map(
                (section) =>
                  section.id !== null && (
                    <option key={section.id} value={section.id}>
                      {section.title}
                    </option>
                  ),
              )}
            </select>
          </FormField>
          <div role="group" aria-label="Order in the section" className="flex gap-2">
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
          </div>
          <fieldset disabled={waiting}>
            <legend className="font-semibold">Without access</legend>
            <div className="flex gap-4">
              {visibilities.map(([visibility, label]) => (
                <label key={visibility} className="flex cursor-pointer items-center gap-2">
                  <input
                    type="radio"
                    name="visibility"
                    checked={tile.visibility === visibility}
                    onChange={() => set({ visibility })}
                    className="accent-primary"
                  />
                  {label}
                </label>
              ))}
            </div>
            <p className="text-sm text-text/70">
              {tile.visibility_overridden ? "Overrides the tile's default." : "The tile's default."}
            </p>
          </fieldset>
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
