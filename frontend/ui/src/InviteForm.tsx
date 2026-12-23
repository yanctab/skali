import { Button, FormField, Message, Panel, SectionTitle, TextInput } from "@skali/kit";
import { useId, useState, type FormEvent } from "react";
import { client } from "./client";
import type { NewLink } from "./SetupLink";
import { userRefusal } from "./userRefusals";

/** Invites a user; `onInvited` follows each invite, with the new account's link. */
export function InviteForm({ onInvited }: { onInvited: (link: NewLink) => void }) {
  const [message, setMessage] = useState<string | null>(null);
  const [waiting, setWaiting] = useState(false);
  const heading = useId();

  async function invite(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const element = event.currentTarget;
    const form = new FormData(element);
    const email = String(form.get("email"));
    // Without a name, the server takes one from the email
    const name = String(form.get("name")).trim() || undefined;
    setMessage(null);
    setWaiting(true);
    try {
      const { user, link } = await client.inviteUser({ email, name });
      element.reset();
      onInvited({ userId: user.id, email: user.email, link });
    } catch (error) {
      setMessage(userRefusal(error, "Could not invite the user. Try again."));
    } finally {
      setWaiting(false);
    }
  }

  return (
    <section aria-labelledby={heading} className="mb-6">
      <Panel>
        <SectionTitle id={heading}>Invite a user</SectionTitle>
        <form onSubmit={invite} className="flex flex-col gap-3 sm:flex-row sm:items-end">
          <FormField label="Email">
            <TextInput name="email" type="email" required />
          </FormField>
          <FormField label="Name (optional)">
            <TextInput name="name" />
          </FormField>
          <Button type="submit" disabled={waiting}>
            Invite
          </Button>
        </form>
        {message && <Message>{message}</Message>}
      </Panel>
    </section>
  );
}
