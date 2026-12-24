import type { TilePageProps } from "@skali/kit";
import { Background } from "./Background";
import { Templates } from "./Templates";
import { Venues } from "./Venues";

/** The settings of the weekend post. */
export function WeekendPostTab(props: Pick<TilePageProps, "client" | "moduleId">) {
  return (
    <div className="flex flex-col gap-6">
      <div className="flex max-w-2xl flex-col gap-6">
        <Background {...props} />
        <Templates {...props} />
      </div>
      <Venues {...props} />
    </div>
  );
}
