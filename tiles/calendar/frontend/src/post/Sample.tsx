import { Panel, SectionTitle } from "@skali/kit";
import { useState } from "react";

interface SampleViewProps {
  moduleId: string;
  /** True when no sample has been saved. */
  missing: boolean;
  onMissing: () => void;
}

/** The saved sample, to see what the post will look like. */
export function SampleView({ moduleId, missing, onMissing }: SampleViewProps) {
  return (
    <Panel>
      <SectionTitle as="h2">Sample</SectionTitle>
      {missing ? (
        <p className="text-muted">No sample yet</p>
      ) : (
        <div className="flex flex-col items-start gap-3">
          {/* Said in words too: its games must not be posted as real ones */}
          <p>An example with made-up games.</p>
          <img
            src={`/api/modules/${moduleId}/weekend-post/sample`}
            alt="Sample of the weekend post, with made-up games"
            onError={onMissing}
            className="h-auto max-w-full rounded-2xl border border-border"
          />
        </div>
      )}
    </Panel>
  );
}

export function Sample({ moduleId }: { moduleId: string }) {
  const [missing, setMissing] = useState(false);
  return <SampleView moduleId={moduleId} missing={missing} onMissing={() => setMissing(true)} />;
}
