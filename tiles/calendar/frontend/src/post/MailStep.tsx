import { ApiError, type Client } from "@skali/client";
import { Hint, Message, Note, PictureFrame, PlainText, type TilePageProps } from "@skali/kit";
import { useEffect, useState } from "react";
import { calendarTexts } from "../texts";
import { said, type Check } from "./checks";
import { MailSendNow } from "./MailSendNow";
import { MailSendToAll } from "./MailSendToAll";
import type { ShortNames } from "./PostRows";

export type { Check };

/** What a preview or a send is asked about: the post as the sender has set it up. */
export interface Asked {
  rows: string[];
  names?: ShortNames;
  /** The post text as it stands in the box. */
  text?: string;
}

/** The mail as it will arrive, as `POST /weekend-post/mail/preview` answers it. */
export interface MailPreview {
  saturday: string;
  sunday: string;
  from: string | null;
  recipients: { count: number; addresses: string[] };
  subject: string;
  text: string;
  png_base64: string | null;
  picture_refused: string | null;
  no_picture_line: string | null;
  checks: Check[];
}

export function readPreview(client: Client, moduleId: string, asked: Asked) {
  return client.postModule<MailPreview>(moduleId, "/weekend-post/mail/preview", asked);
}

/** The mail's parts, in the order a mail program shows them. */
function AsItArrives({ preview }: { preview: MailPreview }) {
  const { from, recipients, subject, text, png_base64, no_picture_line } = preview;
  const value = "min-w-0 pb-2 sm:pb-0";
  return (
    <dl className="grid gap-x-4 gap-y-1 sm:grid-cols-[auto_1fr] sm:gap-y-3">
      <dt className="font-semibold">{calendarTexts.mailFrom}</dt>
      <dd className={value}>{from ?? calendarTexts.noSender}</dd>
      <dt className="font-semibold">{calendarTexts.mailTo}</dt>
      <dd className={value}>
        {recipients.count > 0 ? recipients.addresses.join(", ") : calendarTexts.nobody}
      </dd>
      <dt className="font-semibold">{calendarTexts.mailSubject}</dt>
      <dd className={value}>{subject}</dd>
      <dt className="font-semibold">{calendarTexts.mailText}</dt>
      <dd className={value}>
        <PlainText>{text}</PlainText>
      </dd>
      <dt className="font-semibold">{calendarTexts.mailPicture}</dt>
      <dd className="min-w-0">
        {png_base64 ? (
          <PictureFrame>
            <img src={`data:image/png;base64,${png_base64}`} alt={calendarTexts.pictureAlt} />
          </PictureFrame>
        ) : (
          (no_picture_line ?? calendarTexts.noPictureInMail)
        )}
      </dd>
    </dl>
  );
}

/** How a send went. */
export interface SentNow {
  result: string;
  /** Why it failed. */
  reason: string | null;
}

export function sendToMe(client: Client, moduleId: string, asked: Asked) {
  return client.postModule<SentNow>(moduleId, "/weekend-post/mail/send-to-me", asked);
}

/** With what the sender saw of the weekend, so that a change meanwhile is refused. */
export function sendToEveryone(
  client: Client,
  moduleId: string,
  asked: Asked,
  { saturday, checks }: MailPreview,
) {
  const sent_at = checks.find((check) => check.code === "sent_already")?.sent_at ?? null;
  const body = { ...asked, saturday, sent_at };
  return client.postModule<SentNow>(moduleId, "/weekend-post/mail/send-to-all", body);
}

interface ViewProps {
  preview: MailPreview;
  /** How many games are ticked. */
  games?: number;
  /** The mail is being made anew, so nothing can be sent yet. */
  stale?: boolean;
  toMe?: () => Promise<SentNow>;
  toEveryone?: () => Promise<SentNow>;
  /** After a send, whatever came of it. */
  sent?: () => void;
}

const nothing = async (): Promise<SentNow> => ({ result: "", reason: null });

/** The mail as it will arrive, with what there is to say about it first, and the two sends. */
export function MailStepView({
  preview,
  games = 0,
  stale = false,
  toMe = nothing,
  toEveryone = nothing,
  sent = () => {},
}: ViewProps) {
  const stops = preview.checks.filter((check) => check.blocks);
  return (
    <div className="flex flex-col gap-4">
      {preview.checks.length > 0 && (
        <div className="flex flex-col gap-2">
          {preview.checks.map((check) => (
            <Note key={check.code} tone={check.blocks ? "error" : "warning"}>
              {said(check)}
            </Note>
          ))}
        </div>
      )}
      <AsItArrives preview={preview} />
      <MailSendNow
        // A list of nobody stops only the send to everyone
        disabled={stale || stops.some((check) => check.code !== "no_recipients")}
        send={toMe}
        sent={sent}
      />
      <MailSendToAll
        preview={preview}
        games={games}
        disabled={stale || stops.length > 0}
        send={toEveryone}
        sent={sent}
      />
    </div>
  );
}

/** How long after the last change the mail is made anew, so that typing does not draw it. */
const SETTLE = 400;

type Props = Pick<TilePageProps, "client" | "moduleId"> & {
  /** Null while there is nothing to ask about: no games read, or their text under way. */
  asked: Asked | null;
  /** A ticked game is gone. */
  onRowsChanged: () => void;
  /** Grows after each send: the checks and what was sent have changed. */
  version: number;
  onSent: () => void;
};

/** The third step: the mail as it will arrive. */
export function MailStep(props: Props) {
  const { client, moduleId, asked, version, onRowsChanged, onSent } = props;
  const [read, setRead] = useState<{
    asked: Asked;
    version: number;
    preview: MailPreview;
  } | null>(null);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    if (!asked) return;
    // A later change overtakes the answer to an earlier one
    let overtaken = false;
    const timer = setTimeout(() => {
      readPreview(client, moduleId, asked).then(
        (preview) => {
          if (overtaken) return;
          setFailed(false);
          setRead({ asked, version, preview });
        },
        (error) => {
          if (overtaken) return;
          if (error instanceof ApiError && error.reason === "rows_changed") onRowsChanged();
          else setFailed(true);
        },
      );
    }, SETTLE);
    return () => {
      overtaken = true;
      clearTimeout(timer);
    };
  }, [client, moduleId, asked, version]);

  if (failed) return <Message>{calendarTexts.previewUnread}</Message>;
  if (!read) return <Hint>{asked ? calendarTexts.previewing : calendarTexts.mailBeforeGames}</Hint>;
  // What is sent is what is shown: nothing goes while the two differ
  const stale = read.asked !== asked || read.version !== version;
  return (
    <MailStepView
      preview={read.preview}
      games={read.asked.rows.length}
      stale={stale}
      toMe={() => sendToMe(client, moduleId, read.asked)}
      toEveryone={() => sendToEveryone(client, moduleId, read.asked, read.preview)}
      sent={onSent}
    />
  );
}
