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
  /**
   * Asked first at each of those. True keeps the pane open, and a tap outside
   * does nothing else: something in it would be lost, so ask about it here, and
   * set `open` false if it may go.
   */
  holds?: () => boolean;
  /** What is shown of it. */
  detail: ReactNode;
  /** What stands in the side column while nothing is open. */
  aside?: ReactNode;
  /** The content it stands beside. */
  children: ReactNode;
}

/**
 * From here up, in rem, the window has room for the pane beside the content,
 * and the content still for a week's grid (42rem) beside the pane's 22rem, the
 * gap, the page's sides and a scroll bar. Under it, as at 1024 px, it is a sheet.
 */
const WIDE_FROM = 70;
const WIDE = `(min-width: ${WIDE_FROM}rem)`;

/** Whether a window this many pixels wide has the pane beside the content. */
export const besideAt = (pixels: number, rem = 16) => pixels >= WIDE_FROM * rem;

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
  const opener = useRef<HTMLElement | null>(null);
  const wasOpen = useRef(props.open);
  // After the pane or the sheet is gone, and whatever closed it
  useEffect(() => {
    if (wasOpen.current && !props.open) giveFocusBack(document, opener.current);
    wasOpen.current = props.open;
  }, [props.open]);
  return (
    <PaneLayout wide={wide} onPress={(target) => (opener.current = openerOf(target))} {...props} />
  );
}

/** The button, link or row of the content that a tap or Enter was on. */
export function openerOf(target: EventTarget | null): HTMLElement | null {
  return (target as Element | null)?.closest?.<HTMLElement>("button, a[href], [tabindex]") ?? null;
}

/**
 * Gives the focus back to what opened the pane, once it has closed: by its
 * button and by Escape the focus was in it, and a tap beside anything leaves it
 * on the page itself. Where a tap gave it to something else, it stays there.
 */
export function giveFocusBack(page: Document, opener: HTMLElement | null) {
  const lost = !page.activeElement || page.activeElement === page.body;
  if (lost && opener?.isConnected) opener.focus({ preventScroll: true });
}

interface PaneLayoutProps extends DetailPaneProps {
  wide: boolean;
  /** A tap or Enter in the content, before what it opens. */
  onPress?: (target: EventTarget | null) => void;
}

/** The pane in the form the window's width gives it. */
export function PaneLayout(props: PaneLayoutProps) {
  const { wide, open, title, onClose, holds, detail, aside, children, onPress } = props;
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
      <div
        data-pane-content
        className="flex min-w-0 flex-col gap-5"
        onClickCapture={(event) => onPress?.(event.target)}
      >
        {children}
      </div>
      {beside && (
        <SidePane title={title} onClose={onClose} holds={holds}>
          {detail}
        </SidePane>
      )}
      {!beside && aside && <div className="min-w-0">{aside}</div>}
      {!wide && open && (
        <Dialog sheet title={title} onClose={onClose} holds={holds}>
          {detail}
        </Dialog>
      )}
    </div>
  );
}

/**
 * Calls `dismiss` at Escape and at a click on the page outside `element`, until
 * the returned function is called. A dialog over the page is not outside: what
 * is done in it leaves the pane as it is. Where `holds` says so, neither is
 * done, and the click goes no further.
 */
export function onDismiss(
  element: HTMLElement,
  dismiss: () => void,
  holds: () => boolean = () => false,
): () => void {
  const page = element.ownerDocument;
  const inDialog = (target: EventTarget | null) =>
    Boolean((target as Element | null)?.closest?.("dialog"));
  // A click and not a press, so that scrolling by touch closes nothing; and
  // captured, so that a tap on another thing closes this before it opens that
  function click(event: Event) {
    const { target } = event;
    if (element.contains(target as Node) || inDialog(target)) return;
    if (!holds()) return dismiss();
    // Captured on the page itself, so what was tapped hears nothing of it
    event.preventDefault();
    event.stopPropagation();
  }
  function key(event: Event) {
    const { key, defaultPrevented, target } = event as KeyboardEvent;
    if (key !== "Escape" || defaultPrevented || inDialog(target)) return;
    if (holds()) event.preventDefault();
    else dismiss();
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
  holds?: () => boolean;
  children: ReactNode;
}

function SidePane({ title, onClose, holds, children }: SidePaneProps) {
  const pane = useRef<HTMLElement>(null);
  const heading = useId();
  const close = useRef(onClose);
  const held = useRef(holds);
  useEffect(() => {
    close.current = onClose;
    held.current = holds;
  });

  // It takes the focus; the pane round it gives it back when it closes
  useLayoutEffect(() => {
    pane.current!.focus({ preventScroll: true });
  }, []);

  useEffect(
    () =>
      onDismiss(
        pane.current!,
        () => close.current(),
        () => held.current?.() ?? false,
      ),
    [],
  );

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
        <Button variant="quiet" size="sm" onClick={() => holds?.() || onClose()}>
          {kitTexts.close}
        </Button>
      </div>
      {children}
    </section>
  );
}
