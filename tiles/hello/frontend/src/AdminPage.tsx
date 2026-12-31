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
import { helloTexts } from "./texts";

/** Why the server refused a greeting, by its reason. */
function refusal(error: unknown): string {
  const reason = error instanceof ApiError ? error.reason : null;
  if (reason === "text_empty") return helloTexts.emptyGreeting;
  if (reason === "text_too_long") return helloTexts.greetingTooLong;
  return helloTexts.changeFailed;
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
    <PageLayout title={helloTexts.settingsTitle} lead={helloTexts.settingsLead}>
      <div className="max-w-md">
        <Panel>
          <SectionTitle icon={<MessageSquare size={20} />}>
            {helloTexts.settingsSection}
          </SectionTitle>
          {failed && <Message>{helloTexts.loadFailed}</Message>}
          {greeting !== null && (
            <form onSubmit={submit} className="flex flex-col items-start gap-4">
              {message && <Message>{message}</Message>}
              {done && <p role="status">{helloTexts.changed}</p>}
              <div className="w-full">
                <FormField label={helloTexts.greetingLabel}>
                  <TextInput name="text" defaultValue={greeting} />
                </FormField>
              </div>
              <Button type="submit" aria-disabled={waiting}>
                {helloTexts.change}
              </Button>
            </form>
          )}
        </Panel>
      </div>
    </PageLayout>
  );
}
