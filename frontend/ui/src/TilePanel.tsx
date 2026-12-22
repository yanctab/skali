// The property panel of the edit view: the settings of the selected tile. Each
// change is saved at once, and `onChanged` then has the panel fetched again.

import {
  ApiError,
  type AdminTile,
  type Grant,
  type PanelSection,
  type TileChange,
  type Visibility,
} from "@skali/client";
import { Button, FormField, Message } from "@skali/kit";
import { useEffect, useState } from "react";
import { client } from "./client";

/** Why the server refused a change, as far as it says. */
function refusal(error: unknown): string {
  if (!(error instanceof ApiError)) {
    return "Could not change the tile. Try again.";
  }
  // A tile or a section that is gone is refused without a reason
  if (error.status === 404) {
    return "That tile or section no longer exists.";
  }
  return `The server refused the change: ${error.reason ?? error.status}.`;
}

function grantName(grant: Grant): string {
  if (grant === "logged_in") {
    return "All logged-in users";
  }
  return grant === "public" ? "The public" : `Group: ${grant.group}`;
}

const visibilities: [Visibility, string][] = [
  ["locked", "Locked"],
  ["hidden", "Hidden"],
];

interface TilePanelProps {
  id: string;
  /** The panel's sections; the leading one, without an id, is "no section". */
  sections: PanelSection[];
  /** Grows with every change in the edit view: the tile is fetched again. */
  changes: number;
  onChanged: () => void;
  onClose: () => void;
}

export function TilePanel({ id, sections, changes, onChanged, onClose }: TilePanelProps) {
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
        }
      },
      () => current && setFailed(true),
    );
    return () => {
      current = false;
    };
  }, [id, changes]);

  async function change(wanted: TileChange) {
    setMessage(null);
    setWaiting(true);
    try {
      await client.changeTile(id, wanted);
    } catch (error) {
      setMessage(refusal(error));
    } finally {
      setWaiting(false);
      // After a refusal too: what is shown may be why
      onChanged();
    }
  }

  return (
    // On a narrow screen it lies over the grid, else it stands beside it
    <aside
      aria-label="Tile properties"
      className="fixed inset-y-0 right-0 z-10 flex w-72 shrink-0 flex-col gap-4 overflow-y-auto border border-text/15 bg-surface p-4 shadow-lg sm:sticky sm:top-4 sm:max-h-[calc(100vh-2rem)] sm:rounded-lg sm:shadow-none"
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
              onChange={(event) => void change({ enabled: event.target.checked })}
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
                void change({ section: value === "" ? null : Number(value) });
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
          <fieldset disabled={waiting}>
            <legend className="font-semibold">Without access</legend>
            <div className="flex gap-4">
              {visibilities.map(([visibility, label]) => (
                <label key={visibility} className="flex cursor-pointer items-center gap-2">
                  <input
                    type="radio"
                    name="visibility"
                    checked={tile.visibility === visibility}
                    onChange={() => void change({ visibility })}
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
