// A browser keeps the hover on what was tapped last, and `(hover: hover)`, which
// tells of the main pointer only, does not stop that on a laptop with a touch
// screen. So the page is marked while the pointer is a finger, and no hover
// variant of motion.css answers on a marked page.

/** Keeps `data-touch` on the page's root element while the pointer is a finger. */
export function trackTouch(root: HTMLElement) {
  function mark(event: Event) {
    root.toggleAttribute("data-touch", (event as PointerEvent).pointerType === "touch");
  }
  // Also over and move: after a tap the mouse may be used without pressing.
  // Captured, so that nothing on the page can stop it
  for (const type of ["pointerover", "pointerdown", "pointermove"]) {
    root.addEventListener(type, mark, { capture: true, passive: true });
  }
}
