import type { ComponentProps, ReactNode } from "react";
import { IconChip } from "./IconChip";

const sizes = {
  h2: "text-section-title",
  h3: "text-tile-title",
};

interface SectionTitleProps {
  /** The level of the heading under the page's title: `h3` within an `h2`'s part. */
  as?: keyof typeof sizes;
  /** For what points to the heading, such as `aria-labelledby` or a `#` link. */
  id?: ComponentProps<"h2">["id"];
  /** Marks what kind of part it heads, in an `IconChip`. For light surfaces. */
  icon?: ReactNode;
  /** The chip's role; one tone for one kind of part. */
  tone?: ComponentProps<typeof IconChip>["tone"];
  children: ReactNode;
}

/**
 * The heading of a part of a page. It takes the text colour of the surface it
 * is on.
 */
export function SectionTitle({ as: Heading = "h2", id, icon, tone, children }: SectionTitleProps) {
  const heading = (
    <Heading
      id={id}
      className={`font-display font-extrabold text-balance wrap-anywhere ${sizes[Heading]}`}
    >
      {children}
    </Heading>
  );
  if (!icon) return heading;
  return (
    <div className="flex items-center gap-3">
      <IconChip tone={tone}>{icon}</IconChip>
      {heading}
    </div>
  );
}
