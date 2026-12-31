import { Button, FormField, Message, PageLayout, Panel, SectionTitle, TextInput } from "@skali/kit";
import { CircleUserRound } from "lucide-react";
import { useState, type FormEvent } from "react";
import { useNavigate, useSearchParams } from "react-router";
import { loginRefusal } from "./passwordRefusals";
import { returnAddress } from "./returnAddress";
import { useSession } from "./session";
import { loginTexts } from "./texts/login";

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
      setMessage(loginRefusal(error));
      setWaiting(false);
      return;
    }
    navigate(returnAddress(params.get("next")), { replace: true });
  }

  return (
    <PageLayout title={loginTexts.login}>
      <div className="max-w-md">
        <Panel>
          <SectionTitle icon={<CircleUserRound size={20} />}>{loginTexts.yourAccount}</SectionTitle>
          <form onSubmit={submit} className="flex flex-col gap-4">
            {message && <Message>{message}</Message>}
            <FormField label={loginTexts.email}>
              <TextInput name="email" type="email" autoComplete="username" required />
            </FormField>
            <FormField label={loginTexts.password}>
              <TextInput name="password" type="password" autoComplete="current-password" required />
            </FormField>
            <Button type="submit" aria-disabled={waiting}>
              {loginTexts.login}
            </Button>
          </form>
        </Panel>
      </div>
    </PageLayout>
  );
}
