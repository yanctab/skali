import {
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useSyncExternalStore,
  type ReactNode,
} from "react";
import { Button } from "./Button";
import { Dialog } from "./Dialog";
import { kitTexts } from "./texts";

interface DetailPaneProps {
  /** Whether something is being looked at. */
  open: boolean;
  /** Names what is looked at. */
  title: string;
  /** Escape, a tap outside or the close button: set `open` false. */
  onClose: () => void;
  /** What is shown of it. */
  detail: ReactNode;
  /** What stands in the side column while nothing is open. */
  aside?: ReactNode;
  /** The content it stands beside. */
  children: ReactNode;
}

/** From here up the window has room for the pane beside the content. */
const WIDE = "(min-width: 64rem)";

function watchWidth(changed: () => void) {
  const query = window.matchMedia(WIDE);
  query.addEventListener("change", changed);
  return () => query.removeEventListener("change", changed);
}

const isWide = () => window.matchMedia(WIDE).matches;

/**
 * One of many things read closer while the others stay in view: beside the
 * content on a wide screen, and as a sheet from the foot on a narrow one. It
 * wraps the content it stands beside, which stays in place as it opens.
 */
export function DetailPane(props: DetailPaneProps) {
  const wide = useSyncExternalStore(watchWidth, isWide, () => false);
  return <PaneLayout wide={wide} {...props} />;
}

/** The pane in the form the window's width gives it. */
export function PaneLayout(props: DetailPaneProps & { wide: boolean }) {
  const { wide, open, title, onClose, detail, aside, children } = props;
  const beside = wide && open;
  return (
    <div
      data-pane
      className={
        beside || (wide && aside)
          ? "grid grid-cols-[minmax(0,1fr)_22rem] items-start gap-5"
          : "flex flex-col gap-5"
      }
    >
      <div data-pane-content className="flex min-w-0 flex-col gap-5">
        {children}
      </div>
      {beside && (
        <SidePane title={title} onClose={onClose}>
          {detail}
        </SidePane>
      )}
      {!beside && aside && <div className="min-w-0">{aside}</div>}
      {!wide && open && (
        <Dialog sheet title={title} onClose={onClose}>
          {detail}
        </Dialog>
      )}
    </div>
  );
}

/**
 * Calls `dismiss` at Escape and at a click on the page outside `element`, until
 * the returned function is called. A dialog over the page is not outside: what
 * is done in it leaves the pane as it is.
 */
export function onDismiss(element: HTMLElement, dismiss: () => void): () => void {
  const page = element.ownerDocument;
  const inDialog = (target: EventTarget | null) =>
    Boolean((target as Element | null)?.closest?.("dialog"));
  // A click and not a press, so that scrolling by touch closes nothing; and
  // captured, so that a tap on another thing closes this before it opens that
  function click({ target }: Event) {
    if (!element.contains(target as Node) && !inDialog(target)) dismiss();
  }
  function key(event: Event) {
    const { key, defaultPrevented, target } = event as KeyboardEvent;
    if (key === "Escape" && !defaultPrevented && !inDialog(target)) dismiss();
  }
  page.addEventListener("click", click, { capture: true });
  page.addEventListener("keydown", key);
  return () => {
    page.removeEventListener("click", click, { capture: true });
    page.removeEventListener("keydown", key);
  };
}

interface SidePaneProps {
  title: string;
  onClose: () => void;
  children: ReactNode;
}

function SidePane({ title, onClose, children }: SidePaneProps) {
  const pane = useRef<HTMLElement>(null);
  const heading = useId();
  const close = useRef(onClose);
  useEffect(() => {
    close.current = onClose;
  });

  // It takes the focus, and gives it back if it still has it when it closes
  useLayoutEffect(() => {
    const element = pane.current!;
    const before = document.activeElement as HTMLElement | null;
    element.focus({ preventScroll: true });
    return () => {
      if (element.contains(document.activeElement)) before?.focus({ preventScroll: true });
    };
  }, []);

  useEffect(() => onDismiss(pane.current!, () => close.current()), []);

  return (
    <section
      ref={pane}
      aria-labelledby={heading}
      tabIndex={-1}
      className="surface-light sticky top-20 flex max-h-[calc(100dvh-6rem)] scroll-pt-20 flex-col gap-4 overflow-y-auto overscroll-contain rounded-panel px-5.5 pb-5.5 wrap-anywhere shadow-panel"
    >
      <div className="sticky top-0 flex items-start gap-3 bg-surface pt-5.5">
        <h2 id={heading} className="min-w-0 flex-1 font-display text-section-title font-extrabold">
          {title}
        </h2>
        <Button variant="quiet" size="sm" onClick={onClose}>
          {kitTexts.close}
        </Button>
      </div>
      {children}
    </section>
  );
}
