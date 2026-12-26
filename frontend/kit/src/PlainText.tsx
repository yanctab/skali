import type { ReactNode } from "react";

/**
 * A long text as it was written, its line breaks kept, in the text face and no
 * wider than can be read.
 */
export function PlainText({ children }: { children: ReactNode }) {
  return <pre className="max-w-[80ch] font-body break-words whitespace-pre-wrap">{children}</pre>;
}
