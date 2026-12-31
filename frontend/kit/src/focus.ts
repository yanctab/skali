// The focus when what had it leaves the page: else it is lost, and the Tab key
// starts over at the top.

/**
 * Call it before a change that may take `from` off the page, such as the button
 * or the form of the change. Once `from` is gone, the focus goes to the first of
 * `instead()` that is on the page. Not if the focus has gone elsewhere meanwhile.
 */
export function focusWhenGone(from: Element, instead: () => (Element | null | undefined)[]) {
  const stop = () => {
    observer.disconnect();
    document.removeEventListener("focusin", moved);
  };
  const moved = (event: FocusEvent) => {
    if (!from.contains(event.target as Node)) stop();
  };
  const observer = new MutationObserver(() => {
    if (from.isConnected) return;
    stop();
    if (document.activeElement && document.activeElement !== document.body) return;
    const next = instead().find((element) => element?.isConnected);
    (next as HTMLElement | null | undefined)?.focus();
  });
  observer.observe(document.body, { childList: true, subtree: true });
  document.addEventListener("focusin", moved);
}

/**
 * The list items after and before the one `from` is in, to go to when it is
 * removed. Ask before the change, and give them `tabIndex={-1}`.
 */
export function rowsBeside(from: Element) {
  const row = from.closest("li");
  return [row?.nextElementSibling, row?.previousElementSibling];
}
