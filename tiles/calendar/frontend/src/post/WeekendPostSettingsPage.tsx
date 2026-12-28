import type { Client } from "@skali/client";
import { Message, PageLayout, Panel, SectionTitle, type TilePageProps } from "@skali/kit";
import { useCallback, useEffect, useState } from "react";
import { calendarTexts } from "../texts";
import { PostMailTab } from "./PostMailTab";
import { PostPictureTab } from "./PostPictureTab";
import { PostTextTab } from "./PostTextTab";
import { SetupList, setupItems, type PostTab, type Setup } from "./SetupList";

const SETUP = "/admin/weekend-post/setup";

/** How the weekend post is made and mailed. */
export function WeekendPostSettingsPage({ client, moduleId }: TilePageProps) {
  const [setup, setSetup] = useState<Setup | null>(null);
  const [failed, setFailed] = useState(false);
  const [isAdmin, setAdmin] = useState(false);
  const [selected, setSelected] = useState<string>("picture");

  const load = useCallback(
    () =>
      client.readModule<Setup>(moduleId, SETUP).then(
        (read) => {
          setSetup(read);
          setFailed(false);
        },
        () => setFailed(true),
      ),
    [client, moduleId],
  );

  useEffect(() => void load(), [load]);
  // Who cannot be told apart from an admin is shown no link to their page
  useEffect(() => {
    client.me().then(
      (user) => setAdmin(user?.is_admin === true),
      () => {},
    );
  }, [client]);

  return (
    <SettingsView
      client={client}
      moduleId={moduleId}
      setup={setup}
      isAdmin={isAdmin}
      failed={failed}
      selected={selected}
      onSelect={setSelected}
      onChanged={() => void load()}
    />
  );
}

interface SettingsViewProps {
  client: Client;
  moduleId: string;
  /** Null until it is read. */
  setup: Setup | null;
  isAdmin: boolean;
  /** The setup could not be read. */
  failed: boolean;
  selected: string;
  onSelect: (tab: string) => void;
  /** Something the setup list tells of may have changed. */
  onChanged: () => void;
}

/** The setup list, and below it the tabs, each marked while something on it is missing. */
export function SettingsView(props: SettingsViewProps) {
  const { client, moduleId, setup, isAdmin, failed, selected, onSelect, onChanged } = props;
  // Only a fix on a tab marks it: the mail server is set up elsewhere
  const missing = setup
    ? setupItems(setup, isAdmin).flatMap(({ fix }) => (fix && "tab" in fix ? [fix.tab] : []))
    : [];
  const marked = (tab: PostTab) =>
    missing.includes(tab) ? calendarTexts.somethingMissing : undefined;
  const tab = { client, moduleId, onChanged };
  return (
    <PageLayout
      title={calendarTexts.postSettings}
      lead={calendarTexts.postSettingsLead}
      tabs={{
        label: calendarTexts.postSettings,
        selected,
        onSelect,
        tabs: [
          {
            id: "picture",
            label: calendarTexts.pictureTab,
            marked: marked("picture"),
            content: <PostPictureTab {...tab} />,
          },
          {
            id: "text",
            label: calendarTexts.textTab,
            marked: marked("text"),
            content: <PostTextTab {...tab} />,
          },
          {
            id: "mail",
            label: calendarTexts.mailTab,
            marked: marked("mail"),
            content: <PostMailTab {...tab} />,
          },
        ],
      }}
    >
      {setup ? (
        <SetupList setup={setup} isAdmin={isAdmin} onOpenTab={onSelect} />
      ) : (
        <Panel>
          <SectionTitle>{calendarTexts.setupTitle}</SectionTitle>
          {failed && <Message>{calendarTexts.setupUnread}</Message>}
        </Panel>
      )}
    </PageLayout>
  );
}
