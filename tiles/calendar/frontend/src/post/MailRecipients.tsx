import { ApiError } from "@skali/client";
import { Button, FormField, Message, TextInput, focusWhenGone, rowsBeside } from "@skali/kit";
import { useState, type FormEvent } from "react";
import { calendarTexts } from "../texts";

export interface Recipient {
  id: number;
  address: string;
}

/** What to say when the server refuses an address. */
function refusal(reason: string | undefined): string | undefined {
  if (reason === "address_invalid") return calendarTexts.addressInvalid;
  if (reason === "recipient_taken") return calendarTexts.addressTaken;
  if (reason === "recipients_full") return calendarTexts.addressesFull;
}

/** What differs between the two lists: the post's, and who is told when it is held. */
function words(list: "recipients" | "held") {
  return list === "held"
    ? {
        empty: calendarTexts.heldEmpty,
        add: calendarTexts.addAddress,
        added: calendarTexts.addressAdded,
        removed: calendarTexts.addressRemoved,
      }
    : {
        empty: calendarTexts.recipientsEmpty,
        add: calendarTexts.addRecipient,
        added: calendarTexts.recipientAdded,
        removed: calendarTexts.recipientRemoved,
      };
}

interface Props {
  /** Which list this is; the post's recipients when left out. */
  list?: "recipients" | "held";
  recipients: Recipient[];
  add: (address: string) => Promise<void>;
  remove: (id: number) => Promise<void>;
}

/** A list of addresses: added one at a time, removed by row. */
export function MailRecipients({ list = "recipients", recipients, add, remove }: Props) {
  const texts = words(list);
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
      const why = error instanceof ApiError ? refusal(error.reason ?? undefined) : undefined;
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
      texts.added,
      calendarTexts.addressNotAdded,
    );
  }

  return (
    <div className="flex flex-col gap-3">
      {recipients.length === 0 ? (
        <p className="text-muted">{texts.empty}</p>
      ) : (
        <ul className="flex flex-col divide-y divide-border">
          {recipients.map((recipient) => (
            <li
              key={recipient.id}
              tabIndex={-1}
              className="flex items-center justify-between gap-3 py-2"
            >
              <span className="min-w-0 break-all">{recipient.address}</span>
              {/* The address gives way, so the button's words stay on one line */}
              <span className="shrink-0">
                <Button
                  variant="quiet"
                  size="sm"
                  aria-disabled={busy}
                  onClick={(event) => {
                    const from = event.currentTarget;
                    const beside = rowsBeside(from);
                    // The list goes with its last address, the field below does not
                    const whole = from.closest("ul")?.parentElement;
                    focusWhenGone(from, () => [...beside, whole?.querySelector("input")]);
                    void change(
                      () => remove(recipient.id),
                      texts.removed,
                      calendarTexts.addressNotRemoved,
                    );
                  }}
                >
                  {calendarTexts.removeAddress}
                  <span className="sr-only"> {recipient.address}</span>
                </Button>
              </span>
            </li>
          ))}
        </ul>
      )}
      <form onSubmit={submit} className="flex flex-col items-start gap-3">
        <div className="self-stretch">
          <FormField
            label={calendarTexts.addressLabel}
            hint={calendarTexts.addressHint}
            error={refused}
          >
            <TextInput
              type="email"
              required
              value={address}
              onChange={(event) => setAddress(event.target.value)}
            />
          </FormField>
        </div>
        <Button type="submit" variant="secondary" aria-disabled={busy}>
          {texts.add}
        </Button>
      </form>
      {failed && <Message>{failed}</Message>}
      <p role="status" className={said ? "" : "sr-only"}>
        {said}
      </p>
    </div>
  );
}
