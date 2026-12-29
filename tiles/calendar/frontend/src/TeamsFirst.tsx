import type { Client, Panel } from "@skali/client";
import { useEffect, useState } from "react";
import { calendarTexts } from "./texts";

/** The tile of the `teams` module where the teams are set up. */
const teamsSettings = "teams-admin";

/**
 * Whether the person may open the teams settings, as the panel says, the way
 * its cards do: the tile is there and available to them. A tile that the panel
 * config does not list is still open to an admin.
 */
export function opensTeamsSettings(panel: Panel): boolean {
  const tile = panel.sections
    .flatMap((section) => section.tiles)
    .find((tile) => tile.id === teamsSettings);
  if (tile === undefined) return panel.admin;
  return tile.state === "available" && tile.enabled;
}

/** Whether the person may open the teams settings; false until the panel is read. */
export function useTeamsSettingsOpen(client: Client): boolean {
  const [open, setOpen] = useState(false);
  useEffect(() => {
    client.panel().then(
      (panel) => setOpen(opensTeamsSettings(panel)),
      () => setOpen(false),
    );
  }, [client]);
  return open;
}

/**
 * Why nothing can be synced or paired yet, with the way to where it is put
 * right to one who may open it, and else whom to ask.
 */
export function TeamsFirst({ teamsOpen }: { teamsOpen: boolean }) {
  if (!teamsOpen) return <>{calendarTexts.teamsFirstAskAdmin}</>;
  return (
    <>
      {calendarTexts.teamsFirst} <a href="/teams/admin">{calendarTexts.teamsSettingsLink}</a>
    </>
  );
}
