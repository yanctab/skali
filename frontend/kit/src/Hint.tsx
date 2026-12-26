import type { HTMLAttributes, ReactNode } from "react";

type HintProps = HTMLAttributes<HTMLElement> & {
  /** `span` within a line of text, `div` around several paragraphs. */
  as?: "p" | "span" | "div";
  children: ReactNode;
};

/** A few small words that help and are not the matter itself, on a light surface. */
export function Hint({ as: Box = "p", children, ...props }: HintProps) {
  return (
    <Box {...props} className="text-sm text-muted">
      {children}
    </Box>
  );
}
