import { Message, PageLayout, type TilePageProps } from "@skali/kit";
import { useEffect, useState } from "react";

/** A first page to build on: what `GET /about` answers. */
export function AboutPage({ client, moduleId }: TilePageProps) {
  const [about, setAbout] = useState<{ tile: string } | null>(null);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    client.readModule<{ tile: string }>(moduleId, "/about").then(setAbout, () => setFailed(true));
  }, [client, moduleId]);

  return (
    <PageLayout title="games">
      {failed && <Message>The page could not be loaded.</Message>}
      {about && <p>This is the {about.tile} tile.</p>}
    </PageLayout>
  );
}
