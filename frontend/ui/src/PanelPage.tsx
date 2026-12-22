import type { Panel } from "@skali/client";
import { Card, PageLayout } from "@skali/kit";
import { lazy, Suspense, useEffect, useState } from "react";
import { Link } from "react-router";
import { panelCards, type Card as PanelCard, type CardState } from "./cards";
import { client } from "./client";
import { EditSwitch } from "./EditSwitch";
import { preview } from "./preview";
import { AddSection, SectionHeading } from "./SectionManager";
import { useSession } from "./session";
import { TilePanel } from "./TilePanel";

const statuses: Record<CardState, string> = {
  available: "Available",
  login_required: "Needs login",
  not_permitted: "Not permitted",
  switched_off: "Switched off",
};

// Loaded with the first card: it brings the table of all icons
const DynamicIcon = lazy(() =>
  import("lucide-react/dynamic").then((module) => ({ default: module.DynamicIcon })),
);

/** Holds an icon's place while it loads. */
const noIcon = () => <span className="block size-8" />;

interface GridCardProps {
  card: PanelCard;
  selected: boolean;
  onSelect: () => void;
}

function GridCard({ card, selected, onSelect }: GridCardProps) {
  const drawn = (
    <Card
      icon={
        <Suspense fallback={noIcon()}>
          <DynamicIcon name={card.icon} size={32} fallback={noIcon} />
        </Suspense>
      }
      title={card.label}
      status={statuses[card.state]}
      disabled={card.greyedOut}
      switchedOff={card.state === "switched_off"}
      selected={selected}
    />
  );
  if (card.selectable) {
    return (
      <button
        type="button"
        aria-pressed={selected}
        onClick={onSelect}
        className="block h-full w-full cursor-pointer text-left"
      >
        {drawn}
      </button>
    );
  }
  return card.target === null ? (
    drawn
  ) : (
    <Link to={card.target} className="block h-full text-text no-underline">
      {drawn}
    </Link>
  );
}

export function PanelPage() {
  const [panel, setPanel] = useState<Panel>({ admin: false, sections: [] });
  const [failed, setFailed] = useState(false);
  // Page state only, so that the edit view is off after every page load
  const [edit, setEdit] = useState(false);
  const [selected, setSelected] = useState<string | null>(null);

  // Counts the changes made here: the panel is fetched again after each
  const [changes, setChanges] = useState(0);

  const { user } = useSession();

  // Asked again at login and logout: the tiles' states depend on who asks.
  // And after a change in the edit view
  useEffect(() => {
    let current = true;
    client.panel().then(
      (answer) => {
        if (current) {
          setPanel(answer);
          setFailed(false);
        }
      },
      () => current && setFailed(true),
    );
    return () => {
      current = false;
    };
  }, [user?.id, changes]);

  if (failed) {
    return <p role="alert">The panel could not be loaded.</p>;
  }
  // The server says who is an admin; for anyone else there is nothing to edit
  const editing = panel.admin && edit;
  const groups = panelCards({
    panel: editing ? panel : preview(panel),
    session: user,
    options: { edit: editing },
  });

  const changed = () => setChanges((count) => count + 1);
  // The tile whose properties are shown
  const opened = editing ? selected : null;
  // The cards of its section, which it can change places with
  const beside = groups.find((group) => group.cards.some((card) => card.id === opened))?.cards;
  // With the property panel beside it, the grid has less room
  const columns =
    opened === null ? "sm:grid-cols-2 lg:grid-cols-4" : "md:grid-cols-2 lg:grid-cols-3";
  // The sections with a heading, which can change places with each other
  const headed = groups.filter((group) => group.id !== null);

  function switchEdit(on: boolean) {
    setEdit(on);
    setSelected(null);
  }

  return (
    <PageLayout
      title="Panel"
      actions={panel.admin && <EditSwitch on={edit} onChange={switchEdit} />}
    >
      {panel.admin && !editing && (
        <p className="mb-4 rounded-md border border-primary/30 bg-primary/5 px-3 py-2 text-sm">
          This is your view as an admin, not what every member sees. Switched-off tiles are left
          out.
        </p>
      )}
      <div className="flex items-start gap-6">
        <div className="flex min-w-0 flex-1 flex-col gap-6">
          {groups.map((group) => (
            <section key={group.id}>
              {editing && group.id !== null ? (
                <SectionHeading
                  id={group.id}
                  title={group.name!}
                  first={group === headed[0]}
                  last={group === headed[headed.length - 1]}
                  onChanged={changed}
                />
              ) : (
                group.name !== null && <h2 className="mb-2 text-lg font-semibold">{group.name}</h2>
              )}
              {group.cards.length === 0 && (
                // Only an admin in edit view sees an empty section: the preview leaves it out
                <p className="text-sm text-text/60">No tiles yet</p>
              )}
              <ul className={`grid grid-cols-1 gap-3 ${columns}`}>
                {group.cards.map((card) => (
                  <li key={card.id}>
                    <GridCard
                      card={card}
                      selected={card.id === selected}
                      onSelect={() => setSelected(card.id)}
                    />
                  </li>
                ))}
              </ul>
            </section>
          ))}
          {editing && <AddSection onChanged={changed} />}
        </div>
        {opened !== null && (
          <TilePanel
            // Another tile starts without the last one's messages
            key={opened}
            id={opened}
            sections={panel.sections}
            // A tile the panel does not show has no neighbours: both are true
            first={(beside?.[0]?.id ?? opened) === opened}
            last={(beside?.[beside.length - 1]?.id ?? opened) === opened}
            changes={changes}
            onChanged={changed}
            onClose={() => setSelected(null)}
          />
        )}
      </div>
    </PageLayout>
  );
}
