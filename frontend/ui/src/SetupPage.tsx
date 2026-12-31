import { ApiError } from "@skali/client";
import {
  Button,
  FormField,
  Message,
  PageLayout,
  Panel,
  SectionTitle,
  TextInput,
  focusWhenGone,
} from "@skali/kit";
import { useRef, useState, type FormEvent } from "react";
import { useLocation } from "react-router";
import { client } from "./client";
import { deadLink, setRefusal } from "./passwordRefusals";
import { RouteArrowLink } from "./RouteArrowLink";
import { loginTexts } from "./texts/login";

function SetPassword({ secret }: { secret: string }) {
  const [done, setDone] = useState(false);
  // A dead link ends the form; a refused password can be tried again
  const [dead, setDead] = useState(secret === "" ? loginTexts.linkUnknown : undefined);
  const [message, setMessage] = useState<string | null>(null);
  const [waiting, setWaiting] = useState(false);
  // What takes the place of the form, and the focus with it
  const after = useRef<HTMLDivElement>(null);

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = new FormData(event.currentTarget);
    setMessage(null);
    setWaiting(true);
    focusWhenGone(event.currentTarget, () => [after.current]);
    try {
      await client.redeemLink(secret, String(form.get("password")));
      setDone(true);
    } catch (error) {
      const refused = error instanceof ApiError ? error : null;
      setDead(deadLink(refused?.reason ?? ""));
      setMessage(setRefusal(error));
      setWaiting(false);
    }
  }

  if (done) {
    return (
      <div ref={after} tabIndex={-1} className="flex flex-col items-start gap-4">
        <p role="status">{loginTexts.passwordSet}</p>
        <RouteArrowLink to="/login">{loginTexts.login}</RouteArrowLink>
      </div>
    );
  }
  if (dead) {
    return (
      <div ref={after} tabIndex={-1}>
        <Message>{dead}</Message>
      </div>
    );
  }
  return (
    <form onSubmit={submit} className="flex flex-col gap-4">
      {message && <Message>{message}</Message>}
      <FormField label={loginTexts.newPassword}>
        <TextInput name="password" type="password" autoComplete="new-password" required />
      </FormField>
      <Button type="submit" aria-disabled={waiting}>
        {loginTexts.setPassword}
      </Button>
    </form>
  );
}

/** Where an invitation, setup or reset link leads: `/setup#<secret>`. */
export function SetupPage() {
  // The secret is in the fragment, which the browser sends to no server
  const secret = useLocation().hash.slice(1);
  return (
    <PageLayout title={loginTexts.setupTitle}>
      <div className="max-w-md">
        <Panel>
          <SectionTitle>{loginTexts.yourNewPassword}</SectionTitle>
          {/* Another link opened in the same tab starts over */}
          <SetPassword key={secret} secret={secret} />
        </Panel>
      </div>
    </PageLayout>
  );
}
