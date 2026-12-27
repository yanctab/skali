import type { ReactElement, ReactNode } from "react";

type Button = ReactElement<{
  "aria-label": string;
  className?: string;
  onClick: () => void;
  children?: ReactNode;
}>;

/** The buttons of an element and what is inside it, for components without hooks. */
export function buttons(node: ReactNode): Button[] {
  if (Array.isArray(node)) return node.flatMap(buttons);
  if (!node || typeof node !== "object" || !("props" in node)) return [];
  const element = node as Button;
  if (element.type === "button") return [element];
  if (typeof element.type === "function") {
    return buttons((element.type as (props: object) => ReactNode)(element.props));
  }
  return buttons(element.props.children);
}
