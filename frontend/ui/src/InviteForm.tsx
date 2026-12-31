import { Button, FormField, Hint, Message, Panel, SectionTitle, TextInput } from "@skali/kit";
import { UserPlus } from "lucide-react";
import { useId, useState, type FormEvent } from "react";
import { addUser } from "./addUser";
import { client } from "./client";
import type { NewLink } from "./SetupLink";
import { usersTexts } from "./texts/users";
import { userRefusal } from "./userRefusals";

/**
 * Adds a user: with an email address by invitation, without one by name only.
 * `onAdded` follows each, with the link of an invitation.
 */
export function InviteForm({ onAdded }: { onAdded: (link: NewLink | null) => void }) {
  const [email, setEmail] = useState("");
  const [name, setName] = useState("");
  const [message, setMessage] = useState<string | null>(null);
  const [waiting, setWaiting] = useState(false);
  const heading = useId();
  const invites = email.trim() !== "";

  async function add(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setMessage(null);
    setWaiting(true);
    try {
      const link = await addUser(client, { email, name });
      setEmail("");
      setName("");
      onAdded(link);
    } catch (error) {
      const failed = invites ? usersTexts.inviteFailed : usersTexts.registerFailed;
      setMessage(userRefusal(error, failed));
    } finally {
      setWaiting(false);
    }
  }

  return (
    <section aria-labelledby={heading}>
      <Panel>
        <SectionTitle id={heading} icon={<UserPlus size={20} />}>
          {usersTexts.inviteHeading}
        </SectionTitle>
        <form onSubmit={add} className="flex flex-col gap-3">
          <div className="flex flex-col gap-3 sm:flex-row sm:items-start">
            <FormField label={usersTexts.name} hint={usersTexts.nameHint}>
              <TextInput
                name="name"
                required={!invites}
                value={name}
                onChange={(e) => setName(e.target.value)}
              />
            </FormField>
            <FormField label={usersTexts.emailOptional}>
              <TextInput
                name="email"
                type="email"
                value={email}
                onChange={(e) => setEmail(e.target.value)}
              />
            </FormField>
          </div>
          <Hint>{usersTexts.addHint}</Hint>
          <div>
            <Button type="submit" aria-disabled={waiting}>
              {invites ? usersTexts.invite : usersTexts.register}
            </Button>
          </div>
        </form>
        {message && <Message>{message}</Message>}
      </Panel>
    </section>
  );
}
