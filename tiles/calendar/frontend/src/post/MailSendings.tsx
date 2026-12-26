import { Badge, Hint, LeadNote, Row, RowList } from "@skali/kit";

/** One weekend's sending, as the record has it. */
export interface Sending {
  saturday: string;
  result: "sent" | "partly_failed" | "failed" | "no_games" | "no_recipients" | "interrupted";
  /** Why it failed, for all or some. */
  reason: string | null;
}

const results: Record<Sending["result"], string> = {
  sent: "Sent",
  partly_failed: "Sent to some",
  failed: "Not sent",
  no_games: "No home games",
  no_recipients: "No recipients",
  interrupted: "Interrupted",
};

/** The ones where someone who should have the post lacks it. */
const missed: Partial<Record<Sending["result"], string>> = {
  partly_failed: "Some missed it",
  failed: "Failed",
  interrupted: "May be incomplete",
};

const month = new Intl.DateTimeFormat("en-GB", { month: "short", timeZone: "UTC" });

/** The last weekends the post was due, the latest first. */
export function MailSendings({ sendings }: { sendings: Sending[] }) {
  if (sendings.length === 0) return <p className="text-muted">Nothing has been sent yet.</p>;
  return (
    <div className="flex flex-col gap-3">
      <RowList>
        {sendings.map(({ saturday, result, reason }) => (
          <Row
            key={saturday}
            lead={
              <>
                {Number(saturday.slice(8, 10))}
                <LeadNote>{month.format(new Date(`${saturday}T00:00:00Z`))}</LeadNote>
              </>
            }
            title={results[result]}
            marks={missed[result] && <Badge tone="danger">{missed[result]}</Badge>}
          >
            {result === "interrupted"
              ? "The mail may not have reached everyone. It is not sent again."
              : reason && `Why: ${reason}.`}
          </Row>
        ))}
      </RowList>
      <Hint>
        Each date is the Saturday of the weekend. A failed send is tried again until the weekend
        starts.
      </Hint>
    </div>
  );
}
