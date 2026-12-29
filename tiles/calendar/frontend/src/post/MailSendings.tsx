import type { Client } from "@skali/client";
import type { TilePageProps } from "@skali/kit";
import { Badge, Hint, LeadNote, Message, Row, RowList, dateFormat } from "@skali/kit";
import { useEffect, useState } from "react";
import { calendarTexts } from "../texts";
import type { Held } from "./HeldNote";

/** One weekend's sending, as the record has it. */
export interface Sending {
  saturday: string;
  result:
    "sent" | "partly_failed" | "failed" | "no_games" | "no_recipients" | "held" | "interrupted";
  /** Why it failed, for all or some. */
  reason: string | null;
  /** The name of who sent it by hand. */
  by?: string | null;
}

type Result = Sending["result"];

/** Why a weekend is held, by the reason the record has. */
function held(reason: string | null): string {
  if (reason === "no_background") return calendarTexts.sendingHeldNoBackground;
  if (reason === "row_too_wide_for_area" || reason === "too_many_games_for_area") {
    return calendarTexts.sendingHeld;
  }
  return calendarTexts.sendingHeldNotDrawn;
}

/** What a row says when all went as it should. */
function plain({ result, reason }: Sending): string | undefined {
  if (result === "sent") return calendarTexts.sendingSent;
  if (result === "no_games") return calendarTexts.sendingNoGames;
  if (result === "no_recipients") return calendarTexts.sendingNoRecipients;
  if (result === "held") return held(reason);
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

function title(sending: Sending): string {
  const { result, reason } = sending;
  if (result === "interrupted") return calendarTexts.sendingInterruptedTitle;
  const why = reason ? reason[0]?.toUpperCase() + reason.slice(1) : undefined;
  return plain(sending) ?? why ?? calendarTexts.sendingNoReason;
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

/** What the record says of the weekly mail. */
export interface Lately {
  sendings: Sending[];
  /** The held weekend that has not started. */
  held: Held | null;
}

/** The record of the weekly mail; nothing is asked for one who may not send. */
export function readLately(client: Client, moduleId: string, maySend: boolean) {
  // The route is for logged-in users: its 401 would send a visitor to the login page
  return maySend ? client.readModule<Lately>(moduleId, "/weekend-post/mail/sendings") : null;
}

/** The record, read again when `version` changes. */
export function useLately(
  { client, moduleId }: Pick<TilePageProps, "client" | "moduleId">,
  version: number,
  maySend: boolean,
): { lately: Lately | null; failed: boolean } {
  const [lately, setLately] = useState<Lately | null>(null);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    readLately(client, moduleId, maySend)?.then(
      (read) => {
        setLately(read);
        setFailed(false);
      },
      () => setFailed(true),
    );
  }, [client, moduleId, version, maySend]);

  return { lately, failed };
}

/** What went out lately. */
export function SentLately({ lately, failed }: ReturnType<typeof useLately>) {
  if (failed) return <Message>{calendarTexts.sendingsUnread}</Message>;
  return lately && <MailSendings sendings={lately.sendings} />;
}
