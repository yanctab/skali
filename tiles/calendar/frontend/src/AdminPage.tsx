import { PageLayout, Tabs, type TilePageProps } from "@skali/kit";
import { WeekendPostTab } from "./post/WeekendPostTab";
import { SourcesTab } from "./Sources";

export function AdminPage({ client, moduleId }: TilePageProps) {
  return (
    <PageLayout title="Calendar settings">
      <Tabs
        label="Calendar settings"
        tabs={[
          {
            id: "sources",
            label: "Sources",
            content: <SourcesTab client={client} moduleId={moduleId} />,
          },
          {
            id: "weekend-post",
            label: "Weekend post",
            content: <WeekendPostTab client={client} moduleId={moduleId} />,
          },
        ]}
      />
    </PageLayout>
  );
}
