import { ArrowLink } from "@skali/kit";
import type { ReactNode } from "react";
import { useHref, useLinkClickHandler } from "react-router";

/** The kit's ArrowLink to a page of the panel, which opens without a reload. */
export function RouteArrowLink({ to, children }: { to: string; children: ReactNode }) {
  return (
    <ArrowLink href={useHref(to)} onClick={useLinkClickHandler(to)}>
      {children}
    </ArrowLink>
  );
}
