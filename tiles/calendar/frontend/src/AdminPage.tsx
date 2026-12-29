import { PageLayout, type TilePageProps } from "@skali/kit";
import { useState } from "react";
import { SourcesTab } from "./Sources";
import { TeamsTab } from "./TeamsTab";
import { calendarTexts } from "./texts";

export function AdminPage({ client, moduleId }: TilePageProps) {
  const [selected, setSelected] = useState("sources");

  return (
    <PageLayout
      title={calendarTexts.calendarSettings}
      lead={calendarTexts.calendarSettingsLead}
      tabs={{
        label: calendarTexts.calendarSettings,
        selected,
        onSelect: setSelected,
        tabs: [
          {
            id: "sources",
            label: calendarTexts.sourcesTab,
            content: <SourcesTab client={client} moduleId={moduleId} />,
          },
          {
            id: "teams",
            label: calendarTexts.teams,
            content: <TeamsTab client={client} moduleId={moduleId} />,
          },
        ],
      }}
    />
  );
}
