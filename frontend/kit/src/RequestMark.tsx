import { ArrowRight, Ban, Check, Eye, FilePen, Send, Timer } from "lucide-react";
import { type RefObject, useLayoutEffect, useRef, useState } from "react";
import { kitTexts } from "./texts";

export type RequestState =
  "draft" | "requested" | "in-progress" | "accepted" | "declined" | "to-review";

/** Where a request about an event stands. */
export interface EventRequest {
  state: RequestState;
  /** The new day and time of an accepted one, as written, such as `Sat 18:00`. */
  movesTo?: string;
}

// Each state has an outline and an icon of its own; the word names it. The
// outline also goes round the event or the row that carries the mark.
const looks = {
  draft: { outline: "border-dashed border-muted", ink: "text-muted", Icon: FilePen },
  requested: { outline: "border-solid border-primary", ink: "text-primary-ink", Icon: Send },
  "in-progress": { outline: "border-dashed border-primary", ink: "text-primary-ink", Icon: Timer },
  accepted: { outline: "border-solid border-secondary", ink: "text-secondary-ink", Icon: Check },
  declined: { outline: "border-solid border-danger", ink: "text-danger", Icon: Ban },
  "to-review": { outline: "border-dotted border-accent-ink", ink: "text-accent-ink", Icon: Eye },
};

const stateWord = (state: RequestState): string =>
  ({
    draft: kitTexts.draft,
    requested: kitTexts.requested,
    "in-progress": kitTexts.inProgress,
    accepted: kitTexts.accepted,
    declined: kitTexts.declined,
    "to-review": kitTexts.toReview,
  })[state];

/** What the mark says, on one line, such as for the name of what carries it. */
export const requestWords = ({ state, movesTo }: EventRequest): string =>
  movesTo ? `${stateWord(state)} ${kitTexts.movesTo} ${movesTo}` : stateWord(state);

/** How much of a request mark is seen: all its words, its word alone, or its icon alone. */
export type RequestFit = "all" | "word" | "icon";

/** The widths, in pixels, of the parts of a mark and of the room it has. */
export interface MarkSizes {
  /** The mark's own padding and border, left and right. */
  chrome: number;
  icon: number;
  /** Between the icon and the word, and between the word and the new time. */
  gap: number;
  word: number;
  /** The new time with its arrow; 0 for none. */
  moves: number;
  room: number;
}

/** How much of a mark fits its room: the new time goes first, then the word. */
export function requestFit({ chrome, icon, gap, word, moves, room }: MarkSizes): RequestFit {
  const withWord = chrome + icon + gap + word;
  if (withWord + (moves ? gap + moves : 0) <= room) return "all";
  return withWord <= room ? "word" : "icon";
}

const px = (value: string) => parseFloat(value) || 0;

/** The box whose width the mark's line has: the first one up that is not inline. */
function lineOf(element: HTMLElement): HTMLElement | null {
  let up = element.parentElement;
  while (up && /^(inline|contents)/.test(getComputedStyle(up).display)) up = up.parentElement;
  return up;
}

/** How much of the mark fits where it is, measured again whenever its line's width changes. */
function useFit(pill: RefObject<HTMLSpanElement | null>): RequestFit {
  const [fit, setFit] = useState<RequestFit>("all");
  useLayoutEffect(() => {
    const mark = pill.current;
    const line = mark && lineOf(mark);
    if (!mark || !line) return;
    const [icon, word, moves] = mark.children as unknown as HTMLElement[];
    const measure = () => {
      const own = getComputedStyle(mark);
      const box = getComputedStyle(line);
      setFit(
        requestFit({
          chrome:
            px(own.paddingLeft) +
            px(own.paddingRight) +
            px(own.borderLeftWidth) +
            px(own.borderRightWidth),
          icon: icon?.getBoundingClientRect().width ?? 0,
          gap: px(own.columnGap),
          // A part left out is still there for a screen reader, so its width can be read
          word: word?.scrollWidth ?? 0,
          moves: moves?.scrollWidth ?? 0,
          room: line.clientWidth - px(box.paddingLeft) - px(box.paddingRight),
        }),
      );
    };
    measure();
    if (typeof ResizeObserver === "undefined") return;
    const watch = new ResizeObserver(measure);
    watch.observe(line);
    let gone = false;
    // The words are measured again once the fonts are in
    void document.fonts?.ready.then(() => gone || measure());
    return () => {
      gone = true;
      watch.disconnect();
    };
  }, [pill]);
  return fit;
}

/**
 * Where a request about an event stands: an outlined pill with an icon and the
 * state's word, never filled, so that it is not taken for a `ClashMark`. For
 * light surfaces. Where its words do not fit, in any view, it leaves out the new
 * time, and then the word, and is its icon alone; a word is never broken.
 */
export function RequestMark({ state, movesTo }: EventRequest) {
  const { outline, ink, Icon } = looks[state];
  const pill = useRef<HTMLSpanElement>(null);
  const fit = useFit(pill);
  // Its words are its name and its tooltip, also where only its icon is seen
  const said = requestWords({ state, movesTo });
  return (
    <span
      ref={pill}
      role="img"
      aria-label={said}
      title={said}
      className={`inline-flex w-fit max-w-full items-center gap-1 overflow-hidden rounded-box border-2 bg-surface px-1.5 text-badge font-[650] ${outline} ${ink}`}
    >
      <Icon aria-hidden size={12} className="shrink-0" />
      <span className={fit === "icon" ? "sr-only" : "whitespace-nowrap"}>{stateWord(state)}</span>
      {movesTo && (
        <span className={fit === "all" ? "whitespace-nowrap" : "sr-only"}>
          <ArrowRight aria-hidden size={12} className="mr-0.5 inline" />
          <span className="sr-only"> {kitTexts.movesTo} </span>
          <span className="tabular-nums">{movesTo}</span>
        </span>
      )}
    </span>
  );
}

interface OutlineProps {
  state: RequestState;
  /** Where it lies and how its corners are. */
  className?: string;
}

/**
 * The state's outline round what carries the mark, which must be `relative`.
 * It takes no press, and says nothing: the mark does.
 */
export function RequestOutline({ state, className = "inset-0 rounded-field" }: OutlineProps) {
  return (
    <span
      aria-hidden
      className={`pointer-events-none absolute border-2 ${looks[state].outline} ${className}`}
    />
  );
}
