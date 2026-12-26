import type { CSSProperties, ReactNode } from "react";

interface PreviewProps {
  /** What is shown, read out by screen readers. */
  label: string;
  /** Such as the theme variables of what is shown. */
  style?: CSSProperties;
  children: ReactNode;
}

/** A frame around a page or a part that is shown as it would look. */
export function Preview({ label, style, children }: PreviewProps) {
  return (
    <div
      role="group"
      aria-label={label}
      style={style}
      // The focus ring too follows the colours shown
      className="overflow-hidden rounded-panel shadow-panel [--focus-color:var(--theme-primary)]"
    >
      {children}
    </div>
  );
}
