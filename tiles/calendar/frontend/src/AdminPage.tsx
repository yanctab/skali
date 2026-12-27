import { PageLayout, type TilePageProps } from "@skali/kit";
import { SourcesTab } from "./Sources";
import { calendarTexts } from "./texts";

export function AdminPage({ client, moduleId }: TilePageProps) {
  return (
    <PageLayout title={calendarTexts.calendarSettings} lead={calendarTexts.calendarSettingsLead}>
      <SourcesTab client={client} moduleId={moduleId} />
    </PageLayout>
  );
}
