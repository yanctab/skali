import { Button, FormField, Message, PageLayout, Panel, SectionTitle, TextInput } from "@skali/kit";
import { KeyRound } from "lucide-react";
import { useState, type FormEvent } from "react";
import { Navigate } from "react-router";
import { client } from "./client";
import { changeRefusal } from "./passwordRefusals";
import { loginAddress } from "./returnAddress";
import { useSession } from "./session";
import { loginTexts } from "./texts/login";

/** Where a member changes their password. */
export function AccountPage() {
  const { user, visitor } = useSession();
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

  if (visitor) {
    return <Navigate to={loginAddress("/account")} replace />;
  }
  // No form before the server has said that someone is logged in
  if (user === null) {
    return null;
  }

  return (
    <PageLayout title={loginTexts.accountTitle} lead={loginTexts.accountLead}>
      <div className="max-w-md">
        <Panel>
          <SectionTitle icon={<KeyRound size={20} />}>{loginTexts.yourPassword}</SectionTitle>
          <form onSubmit={submit} className="flex flex-col gap-4">
            {message && <Message>{message}</Message>}
            {done && <p role="status">{loginTexts.passwordChanged}</p>}
            <FormField label={loginTexts.currentPassword}>
              <TextInput name="current" type="password" autoComplete="current-password" required />
            </FormField>
            <FormField label={loginTexts.newPassword}>
              <TextInput name="password" type="password" autoComplete="new-password" required />
            </FormField>
            <Button type="submit" aria-disabled={waiting}>
              {loginTexts.changePassword}
            </Button>
          </form>
        </Panel>
      </div>
    </PageLayout>
  );
}
