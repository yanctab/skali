import type { Invitation } from "@skali/client";
import { Button, FormField, Message, TextInput } from "@skali/kit";
import { useState, type FormEvent } from "react";
import { client } from "./client";
import { SetupLink } from "./SetupLink";
import { userRefusal } from "./userRefusals";

/** Invites a user and shows the new account's link; `onInvited` follows each invite. */
export function InviteForm({ onInvited }: { onInvited: () => void }) {
  // Kept until the next invite succeeds, so that a refused one does not lose it
  const [invitation, setInvitation] = useState<Invitation>();
  const [message, setMessage] = useState<string | null>(null);
  const [waiting, setWaiting] = useState(false);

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
      setInvitation(await client.inviteUser({ email, name }));
      element.reset();
      onInvited();
    } catch (error) {
      setMessage(userRefusal(error, "Could not invite the user. Try again."));
    } finally {
      setWaiting(false);
    }
  }

  return (
    <section aria-labelledby="invite" className="mb-6 flex flex-col gap-3">
      <h2 id="invite" className="text-lg font-semibold">
        Invite a user
      </h2>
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
      {invitation && <SetupLink email={invitation.user.email} link={invitation.link} />}
    </section>
  );
}
