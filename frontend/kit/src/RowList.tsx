import { Children, cloneElement, isValidElement, type ReactNode } from "react";
import { ClashMark, type ClashKind } from "./ClashMark";
import { ColourDot, type TeamColour } from "./ColourDot";
import { RequestMark, RequestOutline, type EventRequest } from "./RequestMark";

/** Rows of like things, one under the other with a line between. For light surfaces. */
export function RowList({ children }: { children: ReactNode }) {
  return <ul className="flex flex-col divide-y divide-border">{children}</ul>;
}

interface RowProps {
  /**
   * What the rows are read by, such as a time. It has a column of its own, set
   * in the display face; a second line in it is a `LeadNote`.
   */
  lead: ReactNode;
  title: string;
  /** What is wrong with when it is. */
  clash?: ClashKind;
  /** Where a request about it stands; its outline goes round the row. */
  request?: EventRequest;
  /** Its team's colour, a dot before the title. */
  colour?: TeamColour;
  /** Badges and the like, under the title. */
  marks?: ReactNode;
  /** What else there is to know, set quietly. */
  children?: ReactNode;
  /** The thing is off, such as cancelled: lead and title are struck through. Say so in a mark too. */
  struck?: boolean;
  /**
   * Set on a row that can be opened: its title is a button that calls this, and
   * a tap anywhere on the row is a tap on it. A button of its own in `children`
   * must be `relative`, to stay on top.
   */
  onOpen?: () => void;
  /** The focus may be put on the row itself, such as when the one beside it is removed. */
  focusTarget?: boolean;
}

/**
 * The display face gives a colon the width of a digit among even figures, which
 * reads as "10 : 00": each colon is set in its own width instead. A `LeadNote`
 * is in the text face, which does not do that.
 */
function narrowColons(node: ReactNode): ReactNode {
  return Children.map(node, (child) => {
    if (typeof child === "string" && child.includes(":")) {
      // In one span: the lead is a column, which would set each part on a line
      return (
        <span>
          {child.split(/(:)/).map((part, index) =>
            part === ":" ? (
              <span key={index} className="normal-nums">
                :
              </span>
            ) : (
              part
            ),
          )}
        </span>
      );
    }
    if (!isValidElement<{ children?: ReactNode }>(child) || child.type === LeadNote) return child;
    const { children } = child.props;
    return children === undefined ? child : cloneElement(child, {}, narrowColons(children));
  });
}

/** One row of a `RowList`. */
export function Row(props: RowProps) {
  const { lead, title, clash, request, colour, marks, children, struck = false, onOpen } = props;
  const { focusTarget = false } = props;
  const off = struck ? "line-through text-muted" : "";
  const ink = struck ? off : "text-primary-ink";
  return (
    // An outlined row keeps its room also first and last, for the line round it
    <li
      tabIndex={focusTarget ? -1 : undefined}
      className={`flex gap-3.5 py-3.5 ${request ? "" : "first:pt-0 last:pb-0"} ${onOpen || request ? "relative" : ""}`}
    >
      {request && (
        <RequestOutline state={request.state} className="-inset-x-2.5 inset-y-1 rounded-box" />
      )}
      <div
        className={`flex w-19 shrink-0 flex-col font-display text-row-lead font-extrabold tabular-nums [&_.text-sm]:font-body [&_.text-sm]:font-normal ${ink}`}
      >
        {narrowColons(lead)}
      </div>
      <div className="flex min-w-0 flex-1 flex-col gap-0.5">
        <div className="flex flex-wrap items-center gap-x-2.5 gap-y-1.5">
          {/* The dot has a box of its own beside the title's, so it never stands alone on a line */}
          <p className={`flex gap-1.5 font-[650] wrap-anywhere ${off}`}>
            {colour && (
              <span className="flex h-lh shrink-0 items-center">
                <ColourDot colour={colour} />
              </span>
            )}
            <span className="min-w-0">
              {onOpen ? (
                <button
                  type="button"
                  onClick={onOpen}
                  className={`cursor-pointer text-left after:absolute after:inset-0 hover:underline ${off}`}
                >
                  {title}
                </button>
              ) : (
                title
              )}
            </span>
          </p>
          {(clash || request || marks) && (
            <div className="flex flex-wrap items-center gap-2">
              {clash && <ClashMark kind={clash} />}
              {request && <RequestMark {...request} />}
              {marks}
            </div>
          )}
        </div>
        {children && <div className="text-detail wrap-anywhere text-muted">{children}</div>}
      </div>
    </li>
  );
}

/** A second, smaller line in a row's `lead`, such as when something ends. */
export function LeadNote({ children }: { children: ReactNode }) {
  return <span className="font-body text-sm font-normal text-muted">{children}</span>;
}
