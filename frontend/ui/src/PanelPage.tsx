import type { Panel } from "@skali/client";
import { Card, PageLayout } from "@skali/kit";
import { DynamicIcon } from "lucide-react/dynamic";
import { useEffect, useState } from "react";
import { Link } from "react-router";
import { panelCards, type Card as PanelCard, type CardState } from "./cards";
import { client } from "./client";
import { useSession } from "./session";

const statuses: Record<CardState, string> = {
  available: "Available",
  login_required: "Needs login",
  not_permitted: "Not permitted",
  switched_off: "Switched off",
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
      disabled={card.greyedOut}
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
  const [panel, setPanel] = useState<Panel>({ admin: false, sections: [] });
  const [failed, setFailed] = useState(false);

  const { user } = useSession();

  // Asked again at login and logout: the tiles' states depend on who asks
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
  }, [user?.id]);

  if (failed) {
    return <p role="alert">The panel could not be loaded.</p>;
  }
  const groups = panelCards({ panel, session: user, options: { edit: false } });
  return (
    <PageLayout title="Panel">
      <div className="flex flex-col gap-6">
        {groups.map((group) => (
          <section key={group.id}>
            {group.name !== null && <h2 className="mb-2 text-lg font-semibold">{group.name}</h2>}
            <ul className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-4">
              {group.cards.map((card) => (
                <li key={card.id}>
                  <GridCard card={card} />
                </li>
              ))}
            </ul>
          </section>
        ))}
      </div>
    </PageLayout>
  );
}
