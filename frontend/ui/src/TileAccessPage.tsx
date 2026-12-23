// Who has a tile without a group or a grant of their own: all logged-in users,
// or the public.

import { ApiError, type AdminTile } from "@skali/client";
import { Badge, buttonClass, Checkbox, Message, PageLayout, Panel } from "@skali/kit";
import { useEffect, useState } from "react";
import { Link } from "react-router";
import { client } from "./client";
import { Reveal } from "./Reveal";
import { notOnPanel } from "./tileMarks";
import { tileGone, tileRefusal } from "./tileRefusals";

type Everyone = "logged_in" | "public";

/** A change the server refused, told beside its tile. */
interface Refusal {
  tileId: string;
  message: string;
}

export function TileAccessPage() {
  // Null until the server has answered
  const [tiles, setTiles] = useState<AdminTile[] | null>(null);
  const [failed, setFailed] = useState(false);
  const [refusal, setRefusal] = useState<Refusal | null>(null);
  // Told at the top: the lists read anew have no tile to tell it beside
  const [gone, setGone] = useState(false);
  // One change at a time, so that no older list is shown over a newer one
  const [waiting, setWaiting] = useState(false);

  async function load() {
    try {
      const now = await client.listAdminTiles();
      setTiles(now);
      setFailed(false);
      return now;
    } catch {
      setFailed(true);
    }
  }

  useEffect(() => {
    void load();
  }, []);

  async function tick(tile: AdminTile, grant: Everyone, granted: boolean) {
    if (waiting) {
      return;
    }
    setRefusal(null);
    setGone(false);
    setWaiting(true);
    let refused: { error: unknown } | null = null;
    try {
      await (granted ? client.grantTile(tile.id, grant) : client.revokeTile(tile.id, grant));
    } catch (error) {
      refused = { error };
    }
    // The boxes show only what the server has
    const now = await load();
    if (refused) {
      explain(refused.error, tile.id, grant, granted, now);
    }
    setWaiting(false);
  }

  /**
   * The server's 404 does not tell whether the tile or the grant is missing, so
   * the list read after it has to.
   */
  function explain(
    error: unknown,
    tileId: string,
    grant: Everyone,
    granted: boolean,
    now?: AdminTile[],
  ) {
    if (!(error instanceof ApiError && error.status === 404)) {
      setRefusal({ tileId, message: tileRefusal(error) });
      return;
    }
    const current = now?.find((tile) => tile.id === tileId);
    if (now && !current) {
      setGone(true);
    } else if (current?.grants.includes(grant) !== granted) {
      // Without an answer to go by, no more can be said
      setRefusal({ tileId, message: tileRefusal(null) });
    }
  }

  return (
    <PageLayout
      title="Tile access"
      actions={
        <Link to="/admin/groups" className={`${buttonClass("ghost")} text-on-hero no-underline`}>
          Back to Groups
        </Link>
      }
    >
      <div className="flex flex-col gap-3">
        <p>
          Give a tile to every member or to visitors here. A tile ticked for neither is open to the
          groups and users it is granted to, and to admins.
        </p>
        {failed && <Message>The tiles could not be loaded.</Message>}
        {gone && (
          <Reveal>
            <Message>{tileGone}</Message>
          </Reveal>
        )}
        {tiles?.length === 0 && <p>This build has no tiles.</p>}
        <ul aria-label="Tiles" className="flex flex-col gap-3">
          {tiles?.map((tile) => (
            <li key={tile.id} className="break-words">
              <AccessTile
                tile={tile}
                waiting={waiting}
                refusal={refusal?.tileId === tile.id ? refusal.message : null}
                onTick={(grant, granted) => void tick(tile, grant, granted)}
              />
            </li>
          ))}
        </ul>
      </div>
    </PageLayout>
  );
}

interface AccessTileProps {
  tile: AdminTile;
  /** True while a change waits for the server. */
  waiting: boolean;
  /** Why the server refused the last change of this tile. */
  refusal: string | null;
  onTick: (grant: Everyone, granted: boolean) => void;
}

export function AccessTile({ tile, waiting, refusal, onTick }: AccessTileProps) {
  // A public grant only counts for a tile whose rule is public
  const publicAllowed = tile.rule?.kind === "public";

  function box(grant: Everyone, label: string) {
    // Not `disabled`, which would take the keyboard focus off the box
    return (
      <Checkbox
        label={label}
        checked={tile.grants.includes(grant)}
        aria-disabled={waiting}
        onChange={(event) => onTick(grant, event.target.checked)}
      />
    );
  }

  return (
    <Panel>
      <div role="group" aria-labelledby={`tile-${tile.id}`} className="flex flex-col gap-2">
        <div className="flex flex-wrap items-center gap-x-2">
          <h2 id={`tile-${tile.id}`} className="font-semibold">
            {tile.title}
          </h2>
          {!tile.enabled && <Badge tone="danger">Switched off</Badge>}
          {!tile.on_panel && <p className="text-sm text-muted">{notOnPanel}</p>}
        </div>
        {!tile.enabled && <p className="text-sm text-muted">Nobody can use it.</p>}
        {box("logged_in", "All logged-in users")}
        {publicAllowed && box("public", "The public: anyone, without logging in")}
        {publicAllowed && tile.grants.includes("public") && (
          <p className="text-sm text-muted">
            The public includes logged-in users: they may use this tile whether or not they are
            ticked.
          </p>
        )}
        {refusal && <Message>{refusal}</Message>}
      </div>
    </Panel>
  );
}
