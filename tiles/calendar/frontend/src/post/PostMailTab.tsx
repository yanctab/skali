import { Message, Panel, SectionTitle, type TilePageProps } from "@skali/kit";
import { useCallback, useEffect, useState } from "react";
import { MailRecipients, type Recipient } from "./MailRecipients";
import { MailSchedule, type Schedule } from "./MailSchedule";
import { MailSendNow, type SentNow } from "./MailSendNow";
import { MailSendToAll, type Coming } from "./MailSendToAll";
import { MailSendings, type Sending } from "./MailSendings";

const MAIL = "/admin/weekend-post/mail";

type Mail = Schedule & { recipients: Recipient[] };

/** When the weekend post is mailed, to whom, and how the last sendings went. */
export function PostMailTab({
  client,
  moduleId,
  onChanged,
}: Pick<TilePageProps, "client" | "moduleId"> & { onChanged?: () => void }) {
  const [mail, setMail] = useState<Mail | null>(null);
  const [sendings, setSendings] = useState<Sending[] | null>(null);
  const [failed, setFailed] = useState(false);

  const load = useCallback(
    () =>
      Promise.all([
        client.readModule<Mail>(moduleId, MAIL),
        client.readModule<{ sendings: Sending[] }>(moduleId, `${MAIL}/sendings`),
      ]).then(
        ([read, last]) => {
          setMail(read);
          setSendings(last.sendings);
          setFailed(false);
        },
        () => setFailed(true),
      ),
    [client, moduleId],
  );

  useEffect(() => void load(), [load]);

  return (
    <div className="flex max-w-2xl flex-col gap-6">
      {failed && <Message>The mail settings could not be loaded. Reload the page.</Message>}
      <Panel>
        <SectionTitle>Weekly mail</SectionTitle>
        {/* Not before it is read: saving an untouched form would replace it */}
        {mail && (
          <MailSchedule
            stored={mail}
            save={(schedule) => client.writeModule(moduleId, "PUT", MAIL, schedule)}
          />
        )}
        <MailSendNow send={() => client.postModule<SentNow>(moduleId, `${MAIL}/send-to-me`, {})} />
      </Panel>
      <Panel>
        <SectionTitle>Recipients</SectionTitle>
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
      {/* Apart from Send now to me, so that the two are told apart in any colours */}
      <Panel>
        <SectionTitle>Send to everyone now</SectionTitle>
        <MailSendToAll
          read={() => client.readModule<Coming>(moduleId, `${MAIL}/send-to-all`)}
          send={(saw) => client.postModule(moduleId, `${MAIL}/send-to-all`, saw)}
          sent={() => void load()}
        />
      </Panel>
      <Panel>
        <SectionTitle>Last sendings</SectionTitle>
        {sendings && <MailSendings sendings={sendings} />}
      </Panel>
    </div>
  );
}
