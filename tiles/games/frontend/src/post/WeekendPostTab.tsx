import type { TilePageProps } from "@skali/kit";
import { Background } from "./Background";
import { Venues } from "./Venues";

/** The settings of the weekend post. */
export function WeekendPostTab(props: Pick<TilePageProps, "client" | "moduleId">) {
  return (
    <div className="flex flex-col gap-6">
      <div className="max-w-2xl">
        <Background {...props} />
      </div>
      <Venues {...props} />
    </div>
  );
}
