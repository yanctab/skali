import { ApiError } from "@skali/client";
import {
  Button,
  FormField,
  Message,
  PageLayout,
  Panel,
  SectionTitle,
  TextInput,
} from "@skali/kit";
import { useState, type FormEvent } from "react";
import { useLocation } from "react-router";
import { client } from "./client";
import { weaknesses } from "./passwordRefusals";
import { RouteArrowLink } from "./RouteArrowLink";

/** Why a link no longer works, by the server's reason, in words. */
const deadLinks: Record<string, string> = {
  expired: "This link has expired. Ask for a new link.",
  used: "This link has already been used or replaced by a newer one. Ask for a new link.",
  unknown: "This link is not valid. Ask for a new link.",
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
      <>
        <p role="status">Your password is set.</p>
        <RouteArrowLink to="/login">Log in</RouteArrowLink>
      </>
    );
  }
  if (dead) {
    return <Message>{dead}</Message>;
  }
  return (
    <form onSubmit={submit} className="flex flex-col gap-4">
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
      <div className="max-w-md">
        <Panel>
          <SectionTitle>Your new password</SectionTitle>
          {/* Another link opened in the same tab starts over */}
          <SetPassword key={secret} secret={secret} />
        </Panel>
      </div>
    </PageLayout>
  );
}
