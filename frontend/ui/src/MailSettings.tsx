// The Mail part of the General page: the one mail server that every tile sends
// with (ADR 0033 §5).

import {
  ApiError,
  type MailEncryption,
  type MailSettings,
  type MailSettingsChange,
} from "@skali/client";
import {
  Badge,
  Button,
  Checkbox,
  FormField,
  Message,
  Panel,
  SectionTitle,
  Select,
  TextInput,
} from "@skali/kit";
import { Mail } from "lucide-react";
import { useEffect, useState, type FormEvent, type ReactNode } from "react";
import { client } from "./client";
import { MailTestPart } from "./MailTest";
import { mailTexts } from "./texts/mail";

/** What the fields hold. */
export interface MailDraft {
  host: string;
  port: string;
  tls: MailEncryption;
  user: string;
  /** Only what is typed now: the stored one is never given out. */
  password: string;
  from: string;
  fromName: string;
  testInbox: boolean;
}

export function mailDraft({ settings }: MailSettings): MailDraft {
  return {
    host: settings?.host ?? "",
    port: String(settings?.port ?? 587),
    tls: settings?.tls ?? "starttls",
    user: settings?.user ?? "",
    password: "",
    from: settings?.from ?? "",
    fromName: settings?.from_name ?? "",
    testInbox: settings?.test_inbox ?? false,
  };
}

/** Why a change was refused, at the field it is about, or for the form. */
export type MailRefusal = Partial<
  Record<"host" | "port" | "user" | "password" | "from", string>
> & {
  form?: string;
};

function refusalFor(reason: string | null): MailRefusal | null {
  switch (reason) {
    case "mail_no_host":
      return { host: mailTexts.noHost };
    case "mail_no_sender":
      return { from: mailTexts.noSender };
    case "mail_no_host_nor_sender":
      return { host: mailTexts.noHost, from: mailTexts.noSender };
    case "mail_bad_sender":
      return { from: mailTexts.badSender };
    case "mail_no_password":
      return { password: mailTexts.noPassword };
    case "mail_no_key":
      return { password: mailTexts.noKey };
    case "mail_set_by_deployment":
      return { form: mailTexts.byDeployment };
    default:
      return null;
  }
}

/** Saves what the fields hold; answers why it was refused, or null. */
export async function saveMail(
  update: (change: MailSettingsChange) => Promise<void>,
  draft: MailDraft,
): Promise<MailRefusal | null> {
  const port = draft.port.trim();
  if (port && !(/^\d+$/.test(port) && Number(port) >= 1 && Number(port) <= 65535)) {
    return { port: mailTexts.badPort };
  }
  // No login is sent unencrypted
  const login = draft.tls !== "none";
  try {
    await update({
      host: draft.host.trim(),
      port: port ? Number(port) : undefined,
      tls: draft.tls,
      user: (login && draft.user.trim()) || undefined,
      password: (login && draft.password) || undefined,
      from: draft.from.trim(),
      from_name: draft.fromName.trim() || undefined,
      test_inbox: draft.testInbox,
    });
    return null;
  } catch (error) {
    const refusal = error instanceof ApiError ? refusalFor(error.reason) : null;
    if (refusal) {
      return refusal;
    }
    throw error;
  }
}

function status(state: MailSettings["state"]) {
  if (state === "configured") return <Badge tone="primary">{mailTexts.setUp}</Badge>;
  if (state === "test_inbox") return <Badge tone="accent">{mailTexts.testInbox}</Badge>;
  return <Badge tone="danger">{mailTexts.notSetUp}</Badge>;
}

/** What there is to know before the fields are read. */
function Remarks({ mail }: { mail: MailSettings }) {
  return (
    <>
      {mail.problem && (
        <Message>
          {mail.problem === "password_unreadable"
            ? mailTexts.passwordUnreadable
            : mailTexts.noStoredPassword}
        </Message>
      )}
      {mail.source === "none" && (
        <p>
          <strong>{mailTexts.fromNowhere}</strong> {mailTexts.nothingStored}
        </p>
      )}
      {mail.state === "test_inbox" && (
        <p>
          <strong>{mailTexts.testInboxTitle}</strong> {mailTexts.testInboxNote}
        </p>
      )}
      {mail.source === "deployment" && (
        <p>
          <strong>{mailTexts.deploymentTitle}</strong> {mailTexts.deploymentNote}
        </p>
      )}
      {mail.source === "stored" && <p className="text-muted">{mailTexts.fromStored}</p>}
    </>
  );
}

interface MailSettingsViewProps {
  mail: MailSettings;
  draft: MailDraft;
  refusal: MailRefusal;
  waiting: boolean;
  saved: boolean;
  onWrite: (draft: MailDraft) => void;
  onSave: (event: FormEvent<HTMLFormElement>) => void;
  /** What stands below the form. */
  children?: ReactNode;
}

export function MailSettingsView(props: MailSettingsViewProps) {
  const { mail, draft, refusal, waiting, saved, onWrite, onSave } = props;
  const readOnly = mail.source === "deployment";
  const noLogin = draft.tls === "none";
  // Why no password can be typed, if none can
  const noPassword = noLogin ? mailTexts.noLogin : mail.key ? null : mailTexts.noKey;
  const write = (change: Partial<MailDraft>) => onWrite({ ...draft, ...change });
  const field = (name: "host" | "port" | "user" | "password" | "from" | "fromName") => ({
    value: draft[name],
    readOnly,
    onChange: (event: { target: { value: string } }) => write({ [name]: event.target.value }),
  });
  return (
    <Panel>
      <div className="flex flex-wrap items-center justify-between gap-3">
        <SectionTitle icon={<Mail size={20} />}>{mailTexts.title}</SectionTitle>
        {status(mail.state)}
      </div>
      <Remarks mail={mail} />
      <form onSubmit={onSave} noValidate className="flex flex-col gap-5">
        <div className="grid items-start gap-4 sm:grid-cols-2">
          <FormField label={mailTexts.server} error={refusal.host}>
            <TextInput
              autoComplete="off"
              autoCapitalize="none"
              spellCheck={false}
              {...field("host")}
            />
          </FormField>
          <FormField label={mailTexts.port} error={refusal.port}>
            <TextInput inputMode="numeric" autoComplete="off" {...field("port")} />
          </FormField>
          <FormField label={mailTexts.encryption}>
            <Select
              value={draft.tls}
              disabled={readOnly}
              onChange={(event) => write({ tls: event.target.value as MailEncryption })}
            >
              <option value="starttls">{mailTexts.startTls}</option>
              <option value="tls">{mailTexts.tls}</option>
              <option value="none">{mailTexts.noEncryption}</option>
            </Select>
          </FormField>
          <FormField
            label={mailTexts.user}
            hint={readOnly || noLogin ? undefined : mailTexts.userHint}
            error={refusal.user}
          >
            <TextInput
              autoComplete="off"
              autoCapitalize="none"
              spellCheck={false}
              disabled={noLogin}
              {...field("user")}
            />
          </FormField>
          <FormField
            label={mailTexts.password}
            hint={readOnly ? undefined : (noPassword ?? mailTexts.passwordHint)}
            error={refusal.password}
          >
            <TextInput
              type="password"
              // The browser would else put the admin's own password here
              autoComplete="new-password"
              placeholder={
                mail.password_set && !mail.problem && !noLogin ? mailTexts.passwordIsSet : undefined
              }
              disabled={!readOnly && noPassword !== null}
              {...field("password")}
            />
          </FormField>
          <FormField label={mailTexts.sender} error={refusal.from}>
            <TextInput
              inputMode="email"
              autoComplete="off"
              autoCapitalize="none"
              spellCheck={false}
              {...field("from")}
            />
          </FormField>
          <FormField
            label={mailTexts.senderName}
            hint={readOnly ? undefined : mailTexts.senderNameHint}
          >
            <TextInput autoComplete="off" {...field("fromName")} />
          </FormField>
        </div>
        <Checkbox
          label={mailTexts.isTestInbox}
          checked={draft.testInbox}
          disabled={readOnly}
          onChange={(event) => write({ testInbox: event.target.checked })}
        />
        {refusal.form && <Message>{refusal.form}</Message>}
        {!readOnly && (
          <div className="flex flex-wrap items-center gap-4">
            <Button type="submit" aria-disabled={waiting}>
              {mailTexts.save}
            </Button>
            {/* Always there, so that screen readers notice when it gets its text */}
            <p role="status">{saved && mailTexts.saved}</p>
          </div>
        )}
      </form>
      {props.children}
    </Panel>
  );
}

export function MailSettingsPart() {
  // Null until it is loaded
  const [mail, setMail] = useState<MailSettings | null>(null);
  const [draft, setDraft] = useState<MailDraft | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const [refusal, setRefusal] = useState<MailRefusal>({});
  const [saved, setSaved] = useState(false);
  const [waiting, setWaiting] = useState(false);

  function show(stored: MailSettings) {
    setMail(stored);
    setDraft(mailDraft(stored));
  }

  useEffect(() => {
    client
      .mailSettings()
      .then(show)
      .catch(() => setMessage(mailTexts.loadFailed));
  }, []);

  async function save(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    // Save can still be pressed while the settings are saved
    if (waiting || !draft) {
      return;
    }
    setMessage(null);
    setRefusal({});
    setSaved(false);
    setWaiting(true);
    try {
      const refused = await saveMail(client.updateMailSettings, draft);
      if (refused) {
        setRefusal(refused);
        return;
      }
      show(await client.mailSettings());
      setSaved(true);
    } catch {
      setMessage(mailTexts.saveFailed);
    } finally {
      setWaiting(false);
    }
  }

  if (!mail || !draft) {
    return <Panel>{message ? <Message>{message}</Message> : <p>{mailTexts.loading}</p>}</Panel>;
  }
  return (
    <>
      <MailSettingsView
        mail={mail}
        draft={draft}
        refusal={refusal}
        waiting={waiting}
        saved={saved}
        onWrite={(written) => {
          setDraft(written);
          setRefusal({});
          setSaved(false);
        }}
        onSave={(event) => void save(event)}
      >
        <MailTestPart settings={mail} />
      </MailSettingsView>
      {message && <Message>{message}</Message>}
    </>
  );
}
