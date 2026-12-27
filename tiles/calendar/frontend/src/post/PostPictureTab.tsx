import type { TilePageProps } from "@skali/kit";
import { useState } from "react";
import { Background } from "./Background";
import { LookSection } from "./LookSection";

/** How the picture of the weekend post is made. */
export function PostPictureTab({
  onChanged,
  ...props
}: Pick<TilePageProps, "client" | "moduleId"> & { onChanged?: () => void }) {
  // Counts the uploads, so that the preview of the look is drawn anew
  const [background, setBackground] = useState(0);
  return (
    // Its panels stand right in the view, so that the first overlaps the band
    <div className="flex max-w-2xl flex-col gap-6">
      <Background
        {...props}
        onUploaded={() => {
          setBackground((uploads) => uploads + 1);
          onChanged?.();
        }}
      />
      <LookSection {...props} background={background} />
    </div>
  );
}
