import type { Panel, TileState } from "@skali/client";
import { Card, PageLayout } from "@skali/kit";
import { DynamicIcon } from "lucide-react/dynamic";
import { useEffect, useState } from "react";
import { Link } from "react-router";
import { panelCards, type Card as PanelCard } from "./cards";
import { client } from "./client";

const statuses: Record<TileState, string> = {
  available: "Available",
  login_required: "Needs login",
  not_permitted: "Not permitted",
};

function GridCard({ card }: { card: PanelCard }) {
  const drawn = (
    <Card
      // Holds the icon's place while it loads
      icon={
        <DynamicIcon
          name={card.icon}
          size={32}
          fallback={() => <span className="block size-8" />}
        />
      }
      title={card.label}
      status={statuses[card.state]}
      disabled={!card.clickable}
    />
  );
  return card.target === null ? (
    drawn
  ) : (
    <Link to={card.target} className="block h-full text-text no-underline">
      {drawn}
    </Link>
  );
}

export function PanelPage() {
  const [panel, setPanel] = useState<Panel>({ tiles: [] });
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    client.panel().then(setPanel, () => setFailed(true));
  }, []);

  if (failed) {
    return <p role="alert">The panel could not be loaded.</p>;
  }
  // No login in the frontend yet, so whoever looks is a visitor
  const groups = panelCards({ panel, session: null, options: {} });
  return (
    <PageLayout title="Panel">
      {groups.map((group) => (
        <ul key={group.name} className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-4">
          {group.cards.map((card) => (
            <li key={card.id}>
              <GridCard card={card} />
            </li>
          ))}
        </ul>
      ))}
    </PageLayout>
  );
}
