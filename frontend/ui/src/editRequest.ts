// The menu's request, from another page, that the panel opens with edit view
// on. It travels in the router's state, not in the address.

export const editRequestState = { startEditing: true };

/** Turns edit view on if the panel was opened with the request. */
export function takeEditRequest(place: { state: unknown }, turnOn: () => void) {
  if ((place.state as typeof editRequestState | null)?.startEditing) {
    turnOn();
  }
}
