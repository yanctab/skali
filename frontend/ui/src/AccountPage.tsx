import { Button, FormField, Message, PageLayout, TextInput } from "@skali/kit";
import { useState, type FormEvent } from "react";
import { client } from "./client";
import { changeRefusal } from "./passwordRefusals";

/** Where a member changes their password. */
export function AccountPage() {
  const [done, setDone] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const [waiting, setWaiting] = useState(false);

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const element = event.currentTarget;
    const form = new FormData(element);
    setDone(false);
    setMessage(null);
    setWaiting(true);
    try {
      await client.changePassword(String(form.get("current")), String(form.get("password")));
      element.reset();
      setDone(true);
    } catch (error) {
      setMessage(changeRefusal(error));
    }
    setWaiting(false);
  }

  return (
    <PageLayout title="Account">
      <form onSubmit={submit} className="flex max-w-sm flex-col gap-4">
        {message && <Message>{message}</Message>}
        {done && <p role="status">Your password is changed.</p>}
        <FormField label="Current password">
          <TextInput name="current" type="password" autoComplete="current-password" required />
        </FormField>
        <FormField label="New password">
          <TextInput name="password" type="password" autoComplete="new-password" required />
        </FormField>
        <Button type="submit" disabled={waiting}>
          Change password
        </Button>
      </form>
    </PageLayout>
  );
}
