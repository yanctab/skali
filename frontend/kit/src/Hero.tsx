import type { ReactNode } from "react";
import { Eyebrow } from "./Eyebrow";

interface HeroProps {
  /** A few words over the title. */
  eyebrow?: string;
  title?: string;
  /** A few lines under the title. */
  lead?: string;
  /** The level of the title: `p` where it is only shown, not the page's own. */
  as?: "h1" | "p";
  /** Under the words, such as the call to action. */
  children?: ReactNode;
}

/** The welcome on the panel's dark surface. What is left out takes no space. */
export function Hero({ eyebrow, title, lead, as: Title = "h1", children }: HeroProps) {
  return (
    <div className="wrap-anywhere">
      {eyebrow !== undefined && (
        <div className="mb-2 last:mb-0">
          <Eyebrow on="dark">{eyebrow}</Eyebrow>
        </div>
      )}
      {title !== undefined && (
        <Title className="max-w-[14em] font-display text-welcome font-extrabold text-balance">
          {title}
        </Title>
      )}
      {lead !== undefined && (
        <p className="mt-4 max-w-160 text-lg text-on-hero/86 first:mt-0">{lead}</p>
      )}
      {children && <div className="mt-6 flex flex-wrap gap-3 first:mt-0">{children}</div>}
    </div>
  );
}
