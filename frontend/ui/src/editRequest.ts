// The menu's request, from another page, that the panel opens with edit view
// on. It travels in the router's state, not in the address.

import type { Path } from "react-router";

export const editRequestState = { startEditing: true };

/**
 * Turns edit view on if the panel was opened with the request, and replaces the
 * history entry with one without it: neither a reload nor Back asks again.
 */
export function takeEditRequest(
  place: Path & { state: unknown },
  navigate: (to: Path, options: { replace: true; state: null }) => void | Promise<void>,
  turnOn: () => void,
) {
  if ((place.state as typeof editRequestState | null)?.startEditing) {
    turnOn();
    return navigate(place, { replace: true, state: null });
  }
}
