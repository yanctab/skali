import { Button, FormField, PageLayout, TextInput } from "@skali/kit";
import type { FormEvent } from "react";
import { useNavigate, useSearchParams } from "react-router";
import { returnAddress } from "./returnAddress";
import { useSession } from "./session";

export function LoginPage() {
  const { login } = useSession();
  const [params] = useSearchParams();
  const navigate = useNavigate();

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = new FormData(event.currentTarget);
    await login(String(form.get("email")), String(form.get("password")));
    navigate(returnAddress(params.get("next")), { replace: true });
  }

  return (
    <PageLayout title="Log in">
      <form onSubmit={submit} className="flex max-w-sm flex-col gap-4">
        <FormField label="Email">
          <TextInput name="email" type="email" autoComplete="username" required />
        </FormField>
        <FormField label="Password">
          <TextInput name="password" type="password" autoComplete="current-password" required />
        </FormField>
        <Button type="submit">Log in</Button>
      </form>
    </PageLayout>
  );
}
