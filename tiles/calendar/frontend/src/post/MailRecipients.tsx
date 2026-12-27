import { ApiError } from "@skali/client";
import { Button, FormField, Message, TextInput } from "@skali/kit";
import { useState, type FormEvent } from "react";

export interface Recipient {
  id: number;
  address: string;
}

const REFUSALS: Record<string, string> = {
  address_invalid: "Write one email address, such as someone@club.example.",
  recipient_taken: "That address is already on the list.",
  recipients_full: "The list holds 50 addresses, the most it can. Remove one first.",
};

interface Props {
  recipients: Recipient[];
  add: (address: string) => Promise<void>;
  remove: (id: number) => Promise<void>;
}

/** The addresses the post is mailed to: added one at a time, removed by row. */
export function MailRecipients({ recipients, add, remove }: Props) {
  const [address, setAddress] = useState("");
  const [busy, setBusy] = useState(false);
  const [said, setSaid] = useState<string | null>(null);
  const [refused, setRefused] = useState<string | undefined>(undefined);
  const [failed, setFailed] = useState<string | null>(null);

  /** Runs one change of the list; `otherwise` is what to say when it fails. */
  async function change(work: () => Promise<void>, done: string, otherwise: string) {
    setSaid(null);
    setRefused(undefined);
    setFailed(null);
    setBusy(true);
    try {
      await work();
      setSaid(done);
    } catch (error) {
      const why = error instanceof ApiError ? REFUSALS[error.reason ?? ""] : undefined;
      if (why) setRefused(why);
      else setFailed(otherwise);
    }
    setBusy(false);
  }

  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = event.currentTarget;
    void change(
      async () => {
        await add(address);
        setAddress("");
        // Else the emptied field that must be filled in shows as wrong
        form.reset();
      },
      "Recipient added.",
      "Could not add the address. Try again.",
    );
  }

  return (
    <div className="flex flex-col gap-3">
      {recipients.length === 0 ? (
        <p className="text-muted">
          No recipients yet. Add the address of whoever posts the weekend post.
        </p>
      ) : (
        <ul className="flex flex-col divide-y divide-border">
          {recipients.map((recipient) => (
            <li key={recipient.id} className="flex items-center justify-between gap-3 py-2">
              <span className="min-w-0 break-all">{recipient.address}</span>
              <Button
                variant="quiet"
                size="sm"
                disabled={busy}
                onClick={() =>
                  void change(
                    () => remove(recipient.id),
                    "Recipient removed.",
                    "Could not remove the address. Reload the page to see whether it is still there.",
                  )
                }
              >
                Remove<span className="sr-only"> {recipient.address}</span>
              </Button>
            </li>
          ))}
        </ul>
      )}
      <form onSubmit={submit} className="flex flex-col items-start gap-3">
        <div className="self-stretch">
          <FormField label="Email address" hint="They need no account in skali." error={refused}>
            <TextInput
              type="email"
              required
              value={address}
              onChange={(event) => setAddress(event.target.value)}
            />
          </FormField>
        </div>
        <Button type="submit" variant="secondary" disabled={busy}>
          Add recipient
        </Button>
      </form>
      {failed && <Message>{failed}</Message>}
      <p role="status" className={said ? "" : "sr-only"}>
        {said}
      </p>
    </div>
  );
}
