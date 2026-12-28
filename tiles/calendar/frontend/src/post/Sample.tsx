import { PictureFrame, SectionTitle } from "@skali/kit";
import { useState } from "react";
import { calendarTexts } from "../texts";

interface SampleViewProps {
  moduleId: string;
  /** True when no sample has been saved. */
  missing: boolean;
  onMissing: () => void;
}

/** The saved sample, to see what the post will look like. */
export function SampleView({ moduleId, missing, onMissing }: SampleViewProps) {
  return (
    <section className="flex flex-col gap-3">
      <SectionTitle as="h3">{calendarTexts.sample}</SectionTitle>
      {missing ? (
        <p className="text-muted">{calendarTexts.noSample}</p>
      ) : (
        <div className="flex flex-col items-start gap-3">
          {/* Said in words too: its games must not be posted as real ones */}
          <p>{calendarTexts.sampleIs}</p>
          <PictureFrame>
            <img
              src={`/api/modules/${moduleId}/weekend-post/sample`}
              alt={calendarTexts.sampleAlt}
              onError={onMissing}
            />
          </PictureFrame>
        </div>
      )}
    </section>
  );
}

export function Sample({ moduleId }: { moduleId: string }) {
  const [missing, setMissing] = useState(false);
  return <SampleView moduleId={moduleId} missing={missing} onMissing={() => setMissing(true)} />;
}
