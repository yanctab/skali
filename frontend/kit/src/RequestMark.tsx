import { ArrowRight, Ban, Check, Eye, FilePen, Send, Timer } from "lucide-react";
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

/**
 * Where a request about an event stands: an outlined pill with an icon and the
 * state's word, never filled, so that it is not taken for a `ClashMark`. For
 * light surfaces.
 */
export function RequestMark({ state, movesTo }: EventRequest) {
  const { outline, ink, Icon } = looks[state];
  // Its words are its name and its tooltip, also where only its icon is seen
  const said = requestWords({ state, movesTo });
  return (
    <span
      role="img"
      aria-label={said}
      title={said}
      className={`inline-flex w-fit max-w-full items-center gap-1 rounded-box border-2 bg-surface px-1.5 text-badge font-[650] ${outline} ${ink}`}
    >
      <Icon aria-hidden size={12} className="shrink-0" />
      <span className="min-w-0 break-words @max-[8rem]/cell:sr-only @max-[8rem]/hours:sr-only">
        {stateWord(state)}
        {movesTo && (
          <span className="@max-[12rem]/hours:sr-only">
            <ArrowRight aria-hidden size={12} className="mx-0.5 inline" />
            <span className="sr-only"> {kitTexts.movesTo} </span>
            <span className="tabular-nums">{movesTo}</span>
          </span>
        )}
      </span>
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
