import type { TilePageProps } from "@skali/kit";
import { Badge, Hint, LeadNote, Message, Row, RowList, dateFormat } from "@skali/kit";
import { useEffect, useState } from "react";
import { calendarTexts } from "../texts";

/** One weekend's sending, as the record has it. */
export interface Sending {
  saturday: string;
  result: "sent" | "partly_failed" | "failed" | "no_games" | "no_recipients" | "interrupted";
  /** Why it failed, for all or some. */
  reason: string | null;
  /** The name of who sent it by hand. */
  by?: string | null;
}

type Result = Sending["result"];

/** What a row says when all went as it should. */
function plain(result: Result): string | undefined {
  if (result === "sent") return calendarTexts.sendingSent;
  if (result === "no_games") return calendarTexts.sendingNoGames;
  if (result === "no_recipients") return calendarTexts.sendingNoRecipients;
}

/**
 * The state of a sending where someone who should have the post may lack it.
 * The badge names it, so the row's title says why instead.
 */
function state(result: Result): string | undefined {
  if (result === "partly_failed") return calendarTexts.sendingPartly;
  if (result === "failed") return calendarTexts.sendingFailed;
  if (result === "interrupted") return calendarTexts.sendingInterrupted;
}

function title({ result, reason }: Sending): string {
  if (result === "interrupted") return calendarTexts.sendingInterruptedTitle;
  const why = reason ? reason[0]?.toUpperCase() + reason.slice(1) : undefined;
  return plain(result) ?? why ?? calendarTexts.sendingNoReason;
}

const month = dateFormat({ month: "short", timeZone: "UTC" });

/** The last weekends the post was due, the latest first. */
export function MailSendings({ sendings }: { sendings: Sending[] }) {
  if (sendings.length === 0) return <p className="text-muted">{calendarTexts.nothingSent}</p>;
  return (
    <div className="flex flex-col gap-3">
      <RowList>
        {sendings.map((sending) => {
          const { saturday, result, by } = sending;
          const marked = state(result);
          return (
            <Row
              key={saturday}
              lead={
                <>
                  {Number(saturday.slice(8, 10))}
                  <LeadNote>{month.format(new Date(`${saturday}T00:00:00Z`))}</LeadNote>
                </>
              }
              title={title(sending)}
              marks={marked && <Badge tone="danger">{marked}</Badge>}
            >
              {result === "interrupted" && calendarTexts.sendingNotAgain}
              {by && calendarTexts.sentBy(by)}
            </Row>
          );
        })}
      </RowList>
      <Hint>{calendarTexts.sendingDates}</Hint>
    </div>
  );
}

/** What went out lately, read again when `version` changes. */
export function SentLately({
  client,
  moduleId,
  version,
}: Pick<TilePageProps, "client" | "moduleId"> & { version: number }) {
  const [sendings, setSendings] = useState<Sending[] | null>(null);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    client.readModule<{ sendings: Sending[] }>(moduleId, "/weekend-post/mail/sendings").then(
      (read) => {
        setSendings(read.sendings);
        setFailed(false);
      },
      () => setFailed(true),
    );
  }, [client, moduleId, version]);

  if (failed) return <Message>{calendarTexts.sendingsUnread}</Message>;
  return sendings && <MailSendings sendings={sendings} />;
}
