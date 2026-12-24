/**
 * Calls `onPress` at a pointer press on the page outside `element`, until the
 * returned function is called.
 */
export function onOutsidePress(element: HTMLElement, onPress: () => void): () => void {
  const page = element.ownerDocument;
  function press(event: Event) {
    if (!element.contains(event.target as Node)) {
      onPress();
    }
  }
  // Captured, so that nothing on the page can stop it
  page.addEventListener("pointerdown", press, { capture: true });
  return () => page.removeEventListener("pointerdown", press, { capture: true });
}
