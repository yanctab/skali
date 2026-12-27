import { PageLayout, type TilePageProps } from "@skali/kit";
import { calendarTexts } from "../texts";
import { PostMailTab } from "./PostMailTab";
import { PostPictureTab } from "./PostPictureTab";
import { PostTextTab } from "./PostTextTab";

/** How the weekend post is made and mailed. */
export function WeekendPostSettingsPage({ client, moduleId }: TilePageProps) {
  return (
    <PageLayout
      title={calendarTexts.postSettings}
      lead={calendarTexts.postSettingsLead}
      tabs={{
        label: calendarTexts.postSettings,
        tabs: [
          {
            id: "picture",
            label: calendarTexts.pictureTab,
            content: <PostPictureTab client={client} moduleId={moduleId} />,
          },
          {
            id: "text",
            label: calendarTexts.textTab,
            content: <PostTextTab client={client} moduleId={moduleId} />,
          },
          {
            id: "mail",
            label: calendarTexts.mailTab,
            content: <PostMailTab client={client} moduleId={moduleId} />,
          },
        ],
      }}
    />
  );
}
