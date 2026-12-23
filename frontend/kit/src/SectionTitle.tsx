import type { ComponentProps, ReactNode } from "react";

const sizes = {
  h2: "text-2xl",
  h3: "text-lg",
};

interface SectionTitleProps {
  /** The level of the heading under the page's title: `h3` within an `h2`'s part. */
  as?: keyof typeof sizes;
  /** For what points to the heading, such as `aria-labelledby` or a `#` link. */
  id?: ComponentProps<"h2">["id"];
  children: ReactNode;
}

/**
 * The heading of a part of a page. It takes the text colour of the surface it
 * is on.
 */
export function SectionTitle({ as: Heading = "h2", id, children }: SectionTitleProps) {
  return (
    <Heading
      id={id}
      className={`font-display font-extrabold leading-tight tracking-tight text-balance break-words ${sizes[Heading]}`}
    >
      {children}
    </Heading>
  );
}
