import type { TilePageProps } from "@skali/kit";
import { Templates } from "./Templates";
import { Venues } from "./Venues";

/** How the text of the weekend post is written, and which games are home games. */
export function PostTextTab({
  onChanged,
  ...props
}: Pick<TilePageProps, "client" | "moduleId"> & { onChanged?: () => void }) {
  return (
    <div className="flex max-w-2xl flex-col gap-6">
      <Templates {...props} />
      <Venues {...props} onSaved={onChanged} />
    </div>
  );
}
