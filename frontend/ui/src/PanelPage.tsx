import type { Panel } from "@skali/client";
import {
  Button,
  Card,
  cardTargetClass,
  Hero,
  Message,
  Note,
  PageLayout,
  PanelSurface,
  TileGrid,
} from "@skali/kit";
import { ArrowRight, Lock, LogIn, PowerOff } from "lucide-react";
import { useCallback, useEffect, useRef, useState, type Ref } from "react";
import { Link, useLocation, useNavigate } from "react-router";
import {
  accessBadge,
  panelCards,
  type Card as PanelCard,
  type CardSign,
  type CardState,
} from "./cards";
import { client } from "./client";
import { takeEditRequest } from "./editRequest";
import { useEditView } from "./editView";
import { Icon } from "./Icon";
import { preview } from "./preview";
import { Reveal } from "./Reveal";
import { useSession } from "./session";
import { useSiteName } from "./siteName";
import { panelTexts } from "./texts/panel";
import { TileEditBox } from "./TileEditBox";
import { tileGone } from "./tileRefusals";

/** The words for a card's state; a tile that can be used has none. */
const statuses: Record<CardState, () => string | undefined> = {
  available: () => undefined,
  login_required: () => panelTexts.loginToOpen,
  not_permitted: () => panelTexts.notPermitted,
  switched_off: () => panelTexts.switchedOff,
};

const signs: Record<CardSign, typeof Lock> = {
  open: ArrowRight,
  login: LogIn,
  locked: Lock,
  off: PowerOff,
};

interface GridCardProps {
  card: PanelCard;
  /** True while the card's edit box is open. */
  selected: boolean;
  onSelect: () => void;
  /** Given the button of a selectable card. */
  buttonRef?: Ref<HTMLButtonElement>;
}

export function GridCard({ card, selected, onSelect, buttonRef }: GridCardProps) {
  const Sign = card.sign && signs[card.sign];
  const drawn = (
    <Card
      icon={card.icon && <Icon name={card.icon} size={18} />}
      title={card.label}
      description={card.description}
      sign={Sign && <Sign size={18} />}
      // The access badge in the edit view, else the tile's own note
      badge={card.badge ?? card.note?.text}
      badgeTone={card.note?.tone === "attention" ? "accent" : "neutral"}
      status={statuses[card.state]()}
      disabled={card.greyedOut}
      switchedOff={card.state === "switched_off"}
      selected={selected}
    />
  );
  if (card.selectable) {
    return (
      <button
        ref={buttonRef}
        type="button"
        aria-haspopup="dialog"
        aria-expanded={selected}
        onClick={(event) => {
          // Not every browser focuses a clicked button, and the box that had the focus goes
          event.currentTarget.focus();
          onSelect();
        }}
        // The focus ring of a selected card goes around the ring of the selection
        className={`${cardTargetClass} aria-expanded:focus-visible:outline-offset-8`}
      >
        {drawn}
      </button>
    );
  }
  return card.target === null ? (
    drawn
  ) : (
    <Link to={card.target} className={cardTargetClass}>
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
export function Welcome({ panel }: { panel: Panel }) {
  return (
    <div className="mb-9">
      <Hero
        eyebrow={panel.label ?? undefined}
        title={panel.heading ?? undefined}
        lead={panel.description ?? undefined}
      />
    </div>
  );
}

/** The page when the panel cannot be loaded. */
export function PanelUnread() {
  return (
    <PageLayout title={panelTexts.panel}>
      <Message>{panelTexts.panelUnread}</Message>
    </PageLayout>
  );
}

/** Said over the edit view, which stays when the panel cannot be loaded again. */
export function PanelUnreadAgain() {
  return <Message>{panelTexts.panelUnreadAgain}</Message>;
}

interface AdminTopProps {
  editing: boolean;
  /** True when who may use the tiles could not be read: no card has a badge. */
  unread?: boolean;
  onDone: () => void;
}

/**
 * What an admin has over the panel: the editing bar while edit view is on, else
 * the note that the panel shown is the admin's.
 */
export function AdminTop({ editing, unread, onDone }: AdminTopProps) {
  if (!editing) {
    return <Note>{panelTexts.adminView}</Note>;
  }
  return (
    <div className="flex flex-col gap-3">
      <Note>
        <span className="flex flex-wrap items-center justify-between gap-3">
          <span className="font-semibold">{panelTexts.editing}</span>
          <Button variant="accent" size="sm" onClick={onDone}>
            {panelTexts.done}
          </Button>
        </span>
      </Note>
      {unread && <Message>{panelTexts.accessUnread}</Message>}
    </div>
  );
}

export function PanelPage() {
  const [panel, setPanel] = useState<Panel>(unanswered);
  const [failed, setFailed] = useState(false);
  const { editing: edit, setEditing: setEdit } = useEditView();
  const [selected, setSelected] = useState<string | null>(null);

  // The button of the tile whose edit box is open
  const anchor = useRef<HTMLButtonElement>(null);
  // Said when an edit box found its tile gone
  const [gone, setGone] = useState(false);

  // Counts the changes made here: the panel is fetched again after each
  const [changes, setChanges] = useState(0);

  const { user } = useSession();
  const { name } = useSiteName();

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

  // The cards' access badges, read in the edit view and again after each change;
  // null when they could not be read
  const [badges, setBadges] = useState<Map<string, string | null> | null>();
  useEffect(() => {
    if (!editing) return;
    let current = true;
    Promise.all([client.listAdminTiles(), client.listGroups()]).then(
      ([tiles, groups]) => {
        if (!current) return;
        const titles = new Map(groups.map((group) => [group.name, group.title]));
        setBadges(new Map(tiles.map((tile) => [tile.id, accessBadge(tile, titles)])));
      },
      // Better none than what may no longer hold
      () => current && setBadges(null),
    );
    return () => {
      current = false;
    };
  }, [editing, changes]);

  // Asked for from another page, by the menu
  const location = useLocation();
  const navigate = useNavigate();
  useEffect(() => {
    void takeEditRequest(location, navigate, () => setEdit(true));
  }, [location]);

  // Leaving the panel ends the edit view, so that Back does not return to it
  useEffect(() => () => setEdit(false), []);

  // No box stays open from one turn of the edit view to the next
  useEffect(() => {
    setSelected(null);
    setGone(false);
  }, [edit]);

  // Closes the box of this tile only: a click on another tile opens that one's
  const close = useCallback(
    () => setSelected((open) => (open === selected ? null : open)),
    [selected],
  );

  // The edit view stays, with the edit box and what it says about the change
  if (failed && !editing) {
    return <PanelUnread />;
  }
  const groups = panelCards({
    panel: editing ? panel : preview(panel),
    session: user,
    options: { edit: editing, badges: badges ?? undefined },
  });

  const changed = () => setChanges((count) => count + 1);
  // The tile whose edit box is shown
  const opened = editing ? selected : null;
  // With the section off, or none of its texts set, there is no space for it
  const welcomed =
    panel.show_welcome && (panel.label ?? panel.heading ?? panel.description) !== null;

  function select(id: string) {
    setGone(false);
    setSelected((open) => (open === id ? null : id));
  }

  return (
    // With a box open there is room below the last row for it at its highest
    <PanelSurface roomBelow={opened !== null}>
      {/* The visible heading takes its place */}
      {!(welcomed && panel.heading !== null) && <h1 className="sr-only">{name}</h1>}
      {panel.admin && (
        <div className="mb-5">
          <AdminTop editing={editing} unread={badges === null} onDone={() => setEdit(false)} />
        </div>
      )}
      {failed && (
        <div className="mb-5">
          <PanelUnreadAgain />
        </div>
      )}
      {gone && editing && (
        <div className="mb-5">
          <Reveal>
            <Message>{tileGone()}</Message>
          </Reveal>
        </div>
      )}
      {welcomed && <Welcome panel={panel} />}
      <div className="flex flex-col gap-9">
        {groups.map((group, place) => (
          // The config's sections have no id, and titles need not be unique
          <TileGrid key={place} title={group.name ?? undefined}>
            {group.cards.map((card) => (
              <li key={card.id} className="relative">
                <GridCard
                  card={card}
                  selected={card.id === opened}
                  onSelect={() => select(card.id)}
                  buttonRef={card.id === opened ? anchor : undefined}
                />
                {card.id === opened && (
                  <TileEditBox
                    // Another tile starts without the last one's messages
                    key={card.id}
                    id={card.id}
                    title={card.label}
                    anchor={anchor}
                    changes={changes}
                    onChanged={changed}
                    onGone={() => {
                      setGone(true);
                      close();
                    }}
                    onClose={close}
                  />
                )}
              </li>
            ))}
          </TileGrid>
        ))}
      </div>
    </PanelSurface>
  );
}
