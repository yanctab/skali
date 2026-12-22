import { useEffect, useRef, type ReactNode } from "react";

/**
 * Scrolls its content into view when it appears: for what a change far down a
 * page brings up at the top of it.
 */
export function Reveal({ children }: { children: ReactNode }) {
  const element = useRef<HTMLDivElement>(null);

  useEffect(() => {
    element.current!.scrollIntoView({ block: "nearest" });
  }, []);

  return <div ref={element}>{children}</div>;
}
