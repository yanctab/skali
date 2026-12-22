import { ApiError } from "@skali/client";
import { Button, FormField, Message, PageLayout, TextInput } from "@skali/kit";
import { useState, type FormEvent } from "react";
import { Link, useLocation } from "react-router";
import { client } from "./client";

/** Why a link no longer works, by the server's reason, in words. */
const deadLinks: Record<string, string> = {
  expired: "This link has expired. Ask for a new link.",
  used: "This link has already been used or replaced by a newer one. Ask for a new link.",
  unknown: "This link is not valid. Ask for a new link.",
};

/** Why a password was refused, by the server's weakness, in words. */
const weaknesses: Record<string, string> = {
  too_short: "The password is too short. Use at least 10 characters.",
  common: "That password is too common. Choose another one.",
  contains_email: "The password contains your email address. Choose another one.",
};

function SetPassword({ secret }: { secret: string }) {
  const [done, setDone] = useState(false);
  // A dead link ends the form; a refused password can be tried again
  const [dead, setDead] = useState(secret === "" ? deadLinks.unknown : undefined);
  const [message, setMessage] = useState<string | null>(null);
  const [waiting, setWaiting] = useState(false);

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = new FormData(event.currentTarget);
    setMessage(null);
    setWaiting(true);
    try {
      await client.redeemLink(secret, String(form.get("password")));
      setDone(true);
    } catch (error) {
      const refused = error instanceof ApiError ? error : null;
      setDead(deadLinks[refused?.reason ?? ""]);
      setMessage(weaknesses[refused?.weakness ?? ""] ?? "Could not set the password. Try again.");
      setWaiting(false);
    }
  }

  if (done) {
    return (
      <p>
        Your password is set. <Link to="/login">Log in</Link>
      </p>
    );
  }
  if (dead) {
    return <Message>{dead}</Message>;
  }
  return (
    <form onSubmit={submit} className="flex max-w-sm flex-col gap-4">
      {message && <Message>{message}</Message>}
      <FormField label="New password">
        <TextInput name="password" type="password" autoComplete="new-password" required />
      </FormField>
      <Button type="submit" disabled={waiting}>
        Set password
      </Button>
    </form>
  );
}

/** Where an invitation, setup or reset link leads: `/setup#<secret>`. */
export function SetupPage() {
  // The secret is in the fragment, which the browser sends to no server
  const secret = useLocation().hash.slice(1);
  return (
    <PageLayout title="Set a password">
      {/* Another link opened in the same tab starts over */}
      <SetPassword key={secret} secret={secret} />
    </PageLayout>
  );
}
