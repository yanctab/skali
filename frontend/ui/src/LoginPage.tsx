import { ApiError } from "@skali/client";
import { Button, FormField, Message, PageLayout, Panel, SectionTitle, TextInput } from "@skali/kit";
import { CircleUserRound } from "lucide-react";
import { useState, type FormEvent } from "react";
import { useNavigate, useSearchParams } from "react-router";
import { returnAddress } from "./returnAddress";
import { useSession } from "./session";

/** The server's reasons for refusing a login, in words. */
const refusals: Record<string, string> = {
  invalid_credentials: "Wrong email or password.",
  too_many_attempts: "Too many login attempts. Wait a while, then try again.",
};

function explain(error: unknown): string {
  const reason = error instanceof ApiError ? error.reason : null;
  return refusals[reason ?? ""] ?? "Could not log in. Try again.";
}

export function LoginPage() {
  const { login } = useSession();
  const [params] = useSearchParams();
  const navigate = useNavigate();
  const [message, setMessage] = useState<string | null>(null);
  const [waiting, setWaiting] = useState(false);

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = new FormData(event.currentTarget);
    setMessage(null);
    setWaiting(true);
    try {
      await login(String(form.get("email")), String(form.get("password")));
    } catch (error) {
      setMessage(explain(error));
      setWaiting(false);
      return;
    }
    navigate(returnAddress(params.get("next")), { replace: true });
  }

  return (
    <PageLayout title="Log in">
      <div className="max-w-md">
        <Panel>
          <SectionTitle icon={<CircleUserRound size={20} />}>Your account</SectionTitle>
          <form onSubmit={submit} className="flex flex-col gap-4">
            {message && <Message>{message}</Message>}
            <FormField label="Email">
              <TextInput name="email" type="email" autoComplete="username" required />
            </FormField>
            <FormField label="Password">
              <TextInput name="password" type="password" autoComplete="current-password" required />
            </FormField>
            <Button type="submit" disabled={waiting}>
              Log in
            </Button>
          </form>
        </Panel>
      </div>
    </PageLayout>
  );
}
