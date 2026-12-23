import type { Panel } from "@skali/client";
import { Card, Message, PageLayout } from "@skali/kit";
import { ArrowRight, Lock, LogIn, PowerOff } from "lucide-react";
import { useEffect, useState } from "react";
import { Link } from "react-router";
import { panelCards, type Card as PanelCard, type CardSign, type CardState } from "./cards";
import { client } from "./client";
import { EditSwitch } from "./EditSwitch";
import { Icon } from "./Icon";
import { PanelTexts } from "./PanelTexts";
import { preview } from "./preview";
import { AddSection, SectionHeading } from "./SectionManager";
import { useSession } from "./session";
import { useSiteName } from "./siteName";
import { TilePanel } from "./TilePanel";

/** The words for a card's state; a tile that can be used has none. */
const statuses: Record<CardState, string | undefined> = {
  available: undefined,
  login_required: "Log in to open",
  not_permitted: "Not permitted",
  switched_off: "Switched off",
};

const signs: Record<CardSign, typeof Lock> = {
  open: ArrowRight,
  login: LogIn,
  locked: Lock,
  off: PowerOff,
};

interface GridCardProps {
  card: PanelCard;
  selected: boolean;
  onSelect: () => void;
}

function GridCard({ card, selected, onSelect }: GridCardProps) {
  const Sign = card.sign && signs[card.sign];
  const drawn = (
    <Card
      icon={card.icon && <Icon name={card.icon} size={18} />}
      title={card.label}
      description={card.description}
      sign={Sign && <Sign size={18} />}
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
        // The focus ring of a selected card goes around the ring of the selection
        className="block h-full w-full cursor-pointer rounded-2xl text-left aria-pressed:focus-visible:outline-offset-8"
      >
        {drawn}
      </button>
    );
  }
  return card.target === null ? (
    drawn
  ) : (
    <Link to={card.target} className="block h-full rounded-2xl no-underline">
      {drawn}
    </Link>
  );
}

/** The panel until the server has answered. */
const unanswered: Panel = {
  admin: false,
  name: null,
  label: null,
  heading: null,
  description: null,
  show_welcome: true,
  sections: [],
};

/** The welcome section above the tiles; only the texts that are set are shown. */
function Welcome({ panel }: { panel: Panel }) {
  const { label, heading, description } = panel;
  return (
    <div className="mb-11 wrap-anywhere">
      {label !== null && (
        <p className="mb-3 text-sm font-semibold tracking-[0.18em] text-accent uppercase last:mb-0">
          {label}
        </p>
      )}
      {heading !== null && (
        <h1 className="max-w-[15em] text-[clamp(2.5rem,6.4vw,4.5rem)] leading-none tracking-[-0.035em] text-balance">
          {heading}
        </h1>
      )}
      {description !== null && (
        <p className="mt-5.5 max-w-2xl text-[clamp(1.125rem,2vw,1.25rem)] leading-normal text-on-hero/84 first:mt-0">
          {description}
        </p>
      )}
    </div>
  );
}

export function PanelPage() {
  const [panel, setPanel] = useState<Panel>(unanswered);
  const [failed, setFailed] = useState(false);
  // Page state only, so that the edit view is off after every page load
  const [edit, setEdit] = useState(false);
  const [selected, setSelected] = useState<string | null>(null);

  // Counts the changes made here: the panel is fetched again after each
  const [changes, setChanges] = useState(0);

  const { user } = useSession();
  const { name, refresh } = useSiteName();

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

  // The server says who is an admin; for anyone else there is nothing to edit
  const editing = panel.admin && edit && user !== null;

  // The edit view stays, with what was typed there and not yet saved
  if (failed && !editing) {
    return (
      <PageLayout title="Panel">
        <Message>The panel could not be loaded.</Message>
      </PageLayout>
    );
  }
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
  const columns = opened === null ? "sm:grid-cols-2 lg:grid-cols-3" : "md:grid-cols-2";
  // The sections with a heading, which can change places with each other
  const headed = groups.filter((group) => group.id !== null);
  // With the section off, or none of its texts set, there is no space for it.
  // In the edit view its fields take its place
  const welcomed =
    !editing && panel.show_welcome && (panel.label ?? panel.heading ?? panel.description) !== null;

  function switchEdit(on: boolean) {
    setEdit(on);
    setSelected(null);
  }

  return (
    // It reaches at least the bottom of the window, under the 4rem of the menu bar
    <div
      className={`surface-dark hero-glow min-h-[calc(100dvh-4rem)] px-4 pb-20 sm:px-6 ${welcomed || editing ? "pt-[clamp(2.75rem,8vw,6.5rem)]" : "pt-12"}`}
    >
      <div className="mx-auto max-w-6xl">
        {/* The visible heading takes its place */}
        {!(welcomed && panel.heading !== null) && <h1 className="sr-only">{name}</h1>}
        {panel.admin && (
          <div className="mb-5 flex justify-end">
            <EditSwitch on={edit} onChange={switchEdit} />
          </div>
        )}
        {panel.admin && !editing && (
          <p className="mb-5 rounded-2xl border border-on-hero/20 bg-on-hero/5 px-4 py-3 text-sm">
            This is your view as an admin, not what every member sees. Switched-off tiles are left
            out.
          </p>
        )}
        {failed && (
          <div className="mb-5">
            <Message>The panel could not be loaded again. It may have changed.</Message>
          </div>
        )}
        {editing && (
          <PanelTexts
            panel={panel}
            onSaved={() => {
              changed();
              void refresh();
            }}
          />
        )}
        {welcomed && <Welcome panel={panel} />}
        <div className="flex items-start gap-6">
          <div className="flex min-w-0 flex-1 flex-col gap-11">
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
                  group.name !== null && (
                    <h2 className="mb-3.5 font-body text-[1.1875rem] font-bold">{group.name}</h2>
                  )
                )}
                {group.cards.length === 0 && (
                  // Only an admin in edit view sees an empty section: the preview leaves it out
                  <p className="text-sm text-on-hero/77">No tiles yet</p>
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
      </div>
    </div>
  );
}
