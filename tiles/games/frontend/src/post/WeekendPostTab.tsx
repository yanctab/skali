import type { TilePageProps } from "@skali/kit";
import { Venues } from "./Venues";

/** The settings of the weekend post. */
export function WeekendPostTab(props: Pick<TilePageProps, "client" | "moduleId">) {
  return <Venues {...props} />;
}
