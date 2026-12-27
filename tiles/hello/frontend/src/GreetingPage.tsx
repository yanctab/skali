import { Message, PageLayout, Panel, type TilePageProps } from "@skali/kit";
import { useEffect, useState } from "react";
import { helloTexts } from "./texts";

export function GreetingPage({ client, moduleId }: TilePageProps) {
  const [greeting, setGreeting] = useState<string | null>(null);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    client.readModule<{ text: string }>(moduleId, "/greeting").then(
      (answer) => setGreeting(answer.text),
      () => setFailed(true),
    );
  }, [client, moduleId]);

  return (
    <PageLayout title={helloTexts.title} lead={helloTexts.lead}>
      <div className="max-w-md">
        <Panel>{failed ? <Message>{helloTexts.loadFailed}</Message> : <p>{greeting}</p>}</Panel>
      </div>
    </PageLayout>
  );
}
