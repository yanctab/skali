import type { PanelTile } from "@skali/client";
import { useEffect, useState } from "react";
import { client } from "./client";

export function PanelPage() {
  const [tiles, setTiles] = useState<PanelTile[]>([]);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    client.panel().then(
      (panel) => setTiles(panel.tiles),
      () => setFailed(true),
    );
  }, []);

  if (failed) {
    return <p role="alert">The panel could not be loaded.</p>;
  }
  return (
    <ul>
      {tiles.map((tile) => (
        <li key={tile.id}>{tile.title}</li>
      ))}
    </ul>
  );
}
