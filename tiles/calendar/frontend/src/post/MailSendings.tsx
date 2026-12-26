import { Badge, Hint, LeadNote, Row, RowList } from "@skali/kit";

/** One weekend's sending, as the record has it. */
export interface Sending {
  saturday: string;
  result: "sent" | "partly_failed" | "failed" | "no_games" | "no_recipients" | "interrupted";
  /** Why it failed, for all or some. */
  reason: string | null;
}

type Result = Sending["result"];

/** What a row says when all went as it should. */
const plain: Partial<Record<Result, string>> = {
  sent: "Sent",
  no_games: "No home games",
  no_recipients: "No recipients",
};

/**
 * The state of a sending where someone who should have the post may lack it.
 * The badge names it, so the row's title says why instead.
 */
const states: Partial<Record<Result, string>> = {
  partly_failed: "Partly sent",
  failed: "Not sent",
  interrupted: "Interrupted",
};

function title({ result, reason }: Sending): string {
  if (result === "interrupted") return "The mail may not have reached everyone";
  return plain[result] ?? (reason ? reason[0]?.toUpperCase() + reason.slice(1) : "No reason given");
}

const month = new Intl.DateTimeFormat("en-GB", { month: "short", timeZone: "UTC" });

/** The last weekends the post was due, the latest first. */
export function MailSendings({ sendings }: { sendings: Sending[] }) {
  if (sendings.length === 0) return <p className="text-muted">Nothing has been sent yet.</p>;
  return (
    <div className="flex flex-col gap-3">
      <RowList>
        {sendings.map((sending) => {
          const { saturday, result } = sending;
          const state = states[result];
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
              marks={state && <Badge tone="danger">{state}</Badge>}
            >
              {result === "interrupted" && "It is not sent again."}
            </Row>
          );
        })}
      </RowList>
      <Hint>
        Each date is the Saturday of the weekend. A failed send is tried again until the weekend
        starts.
      </Hint>
    </div>
  );
}
