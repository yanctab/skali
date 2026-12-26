import { Message, PageLayout, Panel, type TilePageProps } from "@skali/kit";
import { useEffect, useState } from "react";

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
    <PageLayout title="Hello" lead="A greeting from this panel.">
      <div className="max-w-md">
        <Panel>
          {failed ? <Message>The greeting could not be loaded.</Message> : <p>{greeting}</p>}
        </Panel>
      </div>
    </PageLayout>
  );
}
