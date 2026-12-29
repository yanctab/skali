// "Send a test mail to me", in the Mail part of the General page (ADR 0033 §5).

import { type MailSettings, type MailTest } from "@skali/client";
import { Button, Hint, Message } from "@skali/kit";
import { useState } from "react";
import { client } from "./client";
import { mailTexts } from "./texts/mail";

/** What became of a test: skali's answer, or that it gave none. */
export type MailTestOutcome = MailTest | "unanswered";

/** What went wrong and what to do about it. */
function failureText(result: MailTest & { failure: string }, user?: string): string {
  const server = result.server ?? "";
  switch (result.failure) {
    case "not_configured":
      return mailTexts.testNotConfigured;
    case "password_unreadable":
      return mailTexts.passwordUnreadable;
    case "unreachable":
      return mailTexts.testUnreachable(server);
    case "encryption":
      return mailTexts.testEncryption(server);
    case "login":
      return user && !user.includes("@") ? mailTexts.testLoginNoAt : mailTexts.testLogin;
    case "refused":
      return mailTexts.testRefused(result.code ?? "");
    case "timed_out":
      return mailTexts.testTimedOut(server);
    default:
      return mailTexts.testNotSent;
  }
}

interface MailTestViewProps {
  outcome: MailTestOutcome | null;
  waiting: boolean;
  /** Who signs in to the server, if anyone does. */
  user?: string;
  onSend: () => void;
}

export function MailTestView({ outcome, waiting, user, onSend }: MailTestViewProps) {
  let news = "";
  let wrong: string | null = null;
  if (waiting) {
    news = mailTexts.testSending;
  } else if (outcome === "unanswered") {
    wrong = mailTexts.testUnanswered;
  } else if (outcome?.failure) {
    wrong = failureText({ ...outcome, failure: outcome.failure }, user);
  } else if (outcome) {
    news = outcome.test_inbox ? mailTexts.testCaught(outcome.to) : mailTexts.testSent(outcome.to);
  }
  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
        {/* Stays in place and can hold the focus while the mail is sent */}
        <Button variant="secondary" aria-disabled={waiting} onClick={onSend}>
          {mailTexts.sendTest}
        </Button>
        <Hint>{mailTexts.testHint}</Hint>
      </div>
      {/* Always there, so that screen readers notice when it gets its text */}
      <p role="status" className="break-words">
        {news}
      </p>
      {wrong && <Message>{wrong}</Message>}
    </div>
  );
}

/** `settings` is what is saved: what was said of earlier ones is taken away. */
export function MailTestPart({ settings }: { settings: MailSettings }) {
  const [answered, setAnswered] = useState<{
    of: MailSettings;
    outcome: MailTestOutcome;
  } | null>(null);
  const [waiting, setWaiting] = useState(false);

  async function send() {
    // The button can still be pressed while the mail is sent
    if (waiting) {
      return;
    }
    setAnswered(null);
    setWaiting(true);
    const outcome = await client.sendTestMail().catch(() => "unanswered" as const);
    setAnswered({ of: settings, outcome });
    setWaiting(false);
  }

  return (
    <MailTestView
      outcome={answered?.of === settings ? answered.outcome : null}
      waiting={waiting}
      user={settings.settings?.user ?? undefined}
      onSend={() => void send()}
    />
  );
}
