import { ApiError } from "@skali/client";
import {
  Button,
  FormField,
  Message,
  MessageSquare,
  PageLayout,
  Panel,
  SectionTitle,
  TextInput,
  type TilePageProps,
} from "@skali/kit";
import { useEffect, useState, type FormEvent } from "react";

/** Why the server refused a greeting, by its reason. */
const refusals: Record<string, string> = {
  text_empty: "The greeting cannot be empty.",
  text_too_long: "The greeting is too long. Use at most 200 characters.",
};

function refusal(error: unknown): string {
  const reason = error instanceof ApiError ? error.reason : null;
  return refusals[reason ?? ""] ?? "Could not change the greeting. Try again.";
}

export function AdminPage({ client, moduleId }: TilePageProps) {
  const [greeting, setGreeting] = useState<string | null>(null);
  const [failed, setFailed] = useState(false);
  const [done, setDone] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const [waiting, setWaiting] = useState(false);

  // Read from the route only writers may read: whoever may not is refused
  // the page as a whole
  useEffect(() => {
    client.readModule<{ text: string }>(moduleId, "/admin/greeting").then(
      (answer) => setGreeting(answer.text),
      () => setFailed(true),
    );
  }, [client, moduleId]);

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const text = String(new FormData(event.currentTarget).get("text"));
    setDone(false);
    setMessage(null);
    setWaiting(true);
    try {
      await client.writeModule(moduleId, "PUT", "/greeting", { text });
      setDone(true);
    } catch (error) {
      setMessage(refusal(error));
    }
    setWaiting(false);
  }

  return (
    <PageLayout title="Hello settings" lead="Choose what the Hello page says.">
      <div className="max-w-md">
        <Panel>
          <SectionTitle icon={<MessageSquare size={20} />}>The Hello page</SectionTitle>
          {failed && <Message>The greeting could not be loaded.</Message>}
          {greeting !== null && (
            <form onSubmit={submit} className="flex flex-col items-start gap-4">
              {message && <Message>{message}</Message>}
              {done && <p role="status">The greeting is changed.</p>}
              <div className="w-full">
                <FormField label="Greeting">
                  <TextInput name="text" defaultValue={greeting} />
                </FormField>
              </div>
              <Button type="submit" disabled={waiting}>
                Change greeting
              </Button>
            </form>
          )}
        </Panel>
      </div>
    </PageLayout>
  );
}
