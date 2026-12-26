import type { TilePageProps } from "@skali/kit";
import { useState } from "react";
import { Background } from "./Background";
import { LookSection } from "./LookSection";
import { SaveSample } from "./SaveSample";
import { Templates } from "./Templates";
import { Venues } from "./Venues";

/** The settings of the weekend post. */
export function WeekendPostTab(props: Pick<TilePageProps, "client" | "moduleId">) {
  // Counts the uploads, so that the preview of the look is drawn anew
  const [background, setBackground] = useState(0);
  return (
    <div className="flex flex-col gap-6">
      <div className="max-w-2xl">
        <Background {...props} onUploaded={() => setBackground((uploads) => uploads + 1)} />
      </div>
      <div className="max-w-2xl">
        <LookSection {...props} background={background} />
      </div>
      <div className="max-w-2xl">
        <SaveSample {...props} />
      </div>
      <div className="max-w-2xl">
        <Templates {...props} />
      </div>
      <div className="max-w-2xl">
        <Venues {...props} />
      </div>
    </div>
  );
}
