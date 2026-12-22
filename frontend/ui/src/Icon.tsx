import type { IconName } from "lucide-react/dynamic";
import { lazy, Suspense } from "react";

// Loaded with the first icon: it brings the table of all icons
const DynamicIcon = lazy(() =>
  import("lucide-react/dynamic").then((module) => ({ default: module.DynamicIcon })),
);

/** A Lucide icon by its name. Its place is held while it loads. */
export function Icon({ name, size }: { name: IconName; size: number }) {
  const place = () => <span className="block" style={{ width: size, height: size }} />;
  return (
    <Suspense fallback={place()}>
      <DynamicIcon name={name} size={size} fallback={place} />
    </Suspense>
  );
}
