import type { ReactNode } from "react";

const looks = {
  light: "text-secondary-ink",
  dark: "text-accent",
};

interface EyebrowProps {
  children: ReactNode;
  /** The surface it is on: `dark` for the hero, such as the band under the menu bar. */
  on?: keyof typeof looks;
}

/**
 * A few words over a title that say what kind of thing follows.
 */
export function Eyebrow({ children, on = "light" }: EyebrowProps) {
  return (
    <p className={`text-xs font-semibold tracking-widest break-words uppercase ${looks[on]}`}>
      {children}
    </p>
  );
}
