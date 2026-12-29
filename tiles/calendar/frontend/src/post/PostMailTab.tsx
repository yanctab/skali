import { Message, Panel, SectionTitle, type TilePageProps } from "@skali/kit";
import { useCallback, useEffect, useState } from "react";
import { calendarTexts } from "../texts";
import { MailRecipients, type Recipient } from "./MailRecipients";
import { MailSchedule, type Schedule } from "./MailSchedule";

const MAIL = "/admin/weekend-post/mail";

type Mail = Schedule & { recipients: Recipient[]; held_recipients: Recipient[] };

/** When the weekend post is mailed, and to whom. It is sent from the Weekend post page. */
export function PostMailTab({
  client,
  moduleId,
  onChanged,
}: Pick<TilePageProps, "client" | "moduleId"> & { onChanged?: () => void }) {
  const [mail, setMail] = useState<Mail | null>(null);
  const [failed, setFailed] = useState(false);

  const load = useCallback(
    () =>
      client.readModule<Mail>(moduleId, MAIL).then(
        (read) => {
          setMail(read);
          setFailed(false);
        },
        () => setFailed(true),
      ),
    [client, moduleId],
  );

  useEffect(() => void load(), [load]);

  return (
    <div className="flex max-w-2xl flex-col gap-6">
      {failed && <Message>{calendarTexts.mailSettingsUnread}</Message>}
      <Panel>
        <SectionTitle>{calendarTexts.weeklyMailTitle}</SectionTitle>
        {/* Not before it is read: saving an untouched form would replace it */}
        {mail && (
          <MailSchedule
            stored={mail}
            save={(change) => client.writeModule(moduleId, "PUT", MAIL, change)}
          />
        )}
      </Panel>
      <Panel>
        <SectionTitle>{calendarTexts.recipientsTitle}</SectionTitle>
        {mail && (
          <MailRecipients
            recipients={mail.recipients}
            add={async (address) => {
              await client.writeModule(moduleId, "POST", `${MAIL}/recipients`, { address });
              await load();
              onChanged?.();
            }}
            remove={async (id) => {
              await client.writeModule(moduleId, "DELETE", `${MAIL}/recipients/${id}`);
              await load();
              onChanged?.();
            }}
          />
        )}
      </Panel>
      <Panel>
        <SectionTitle>{calendarTexts.heldListTitle}</SectionTitle>
        {mail && (
          <MailRecipients
            list="held"
            recipients={mail.held_recipients}
            add={async (address) => {
              await client.writeModule(moduleId, "POST", `${MAIL}/held-recipients`, { address });
              await load();
            }}
            remove={async (id) => {
              await client.writeModule(moduleId, "DELETE", `${MAIL}/held-recipients/${id}`);
              await load();
            }}
          />
        )}
      </Panel>
    </div>
  );
}
