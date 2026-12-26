import { PageLayout, type TilePageProps } from "@skali/kit";
import { PostMailTab } from "./post/PostMailTab";
import { PostPictureTab } from "./post/PostPictureTab";
import { PostTextTab } from "./post/PostTextTab";
import { SourcesTab } from "./Sources";

export function AdminPage({ client, moduleId }: TilePageProps) {
  return (
    <PageLayout
      title="Calendar settings"
      lead="Choose where the calendar gets its events, and how the weekend post looks and reads."
      tabs={{
        label: "Calendar settings",
        tabs: [
          {
            id: "sources",
            label: "Sources",
            content: <SourcesTab client={client} moduleId={moduleId} />,
          },
          {
            id: "post-picture",
            label: "Post picture",
            content: <PostPictureTab client={client} moduleId={moduleId} />,
          },
          {
            id: "post-text",
            label: "Post text",
            content: <PostTextTab client={client} moduleId={moduleId} />,
          },
          {
            id: "post-mail",
            label: "Post by mail",
            content: <PostMailTab client={client} moduleId={moduleId} />,
          },
        ],
      }}
    />
  );
}
