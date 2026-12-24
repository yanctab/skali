import { Message, PageLayout, Panel, SectionTitle, type TilePageProps } from "@skali/kit";
import { useEffect, useState } from "react";
import { dayName } from "../schedule";

interface Weekend {
  saturday: string;
  sunday: string;
}

/** The weekend the post is about. */
export function WeekendPostPage({ client, moduleId }: TilePageProps) {
  const [weekend, setWeekend] = useState<Weekend | null>(null);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    client
      .readModule<Weekend>(moduleId, "/weekend-post/weekend")
      .then(setWeekend, () => setFailed(true));
  }, [client, moduleId]);

  return (
    <PageLayout title="Weekend post">
      <div className="flex max-w-2xl flex-col gap-4">
        {failed && (
          <Message>The weekend could not be loaded. Reload the page to try again.</Message>
        )}
        {weekend && (
          <Panel>
            <SectionTitle as="h2">The post is about</SectionTitle>
            <ul className="font-display text-2xl">
              <li>{dayName(weekend.saturday)}</li>
              <li>{dayName(weekend.sunday)}</li>
            </ul>
          </Panel>
        )}
      </div>
    </PageLayout>
  );
}
