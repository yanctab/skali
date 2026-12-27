import { Badge, Button, buttonClass, Check, Panel, SectionTitle, TriangleAlert } from "@skali/kit";
import { calendarTexts } from "../texts";

/** What is set for the post, as the setup route answers it. */
export interface Setup {
  mail: "configured" | "test_inbox" | "missing";
  background: boolean;
  /** How many, as of `recipients`. */
  home_venues: number;
  recipients: number;
}

/** A tab of the settings page. */
export type PostTab = "picture" | "text" | "mail";

/** Where something missing is fixed; `note` says it to those who cannot. */
type Fix = ({ label: string } & ({ tab: PostTab } | { href: string })) | { note: string };

interface Item {
  name: string;
  done: boolean;
  /** How it is, or that it is missing and what follows. */
  said: string;
  fix: Fix | null;
}

/** The four things the weekend post needs. Only an admin can open the General page. */
export function setupItems(setup: Setup, isAdmin: boolean): Item[] {
  const t = calendarTexts;
  const item = (name: string, done: boolean, said: string, fix: Fix): Item => ({
    name,
    done,
    said,
    fix: done ? null : fix,
  });
  const mail = {
    configured: t.mailSetUp,
    test_inbox: t.mailTestInbox,
    missing: t.mailMissing,
  }[setup.mail];
  return [
    item(
      t.mailServer,
      setup.mail === "configured",
      mail,
      isAdmin ? { label: t.setUpMail, href: "/admin/general" } : { note: t.adminSetsUpMail },
    ),
    item(
      t.setupBackground,
      setup.background,
      setup.background ? t.backgroundUploaded : t.backgroundMissing,
      { label: t.uploadBackground, tab: "picture" },
    ),
    item(
      t.setupVenues,
      setup.home_venues > 0,
      setup.home_venues > 0 ? t.venueCount(setup.home_venues) : t.venuesMissing,
      { label: t.addVenues, tab: "text" },
    ),
    item(
      t.setupRecipients,
      setup.recipients > 0,
      setup.recipients > 0 ? t.addressCount(setup.recipients) : t.recipientsMissing,
      { label: t.addRecipients, tab: "mail" },
    ),
  ];
}

interface SetupListProps {
  setup: Setup;
  isAdmin: boolean;
  onOpenTab: (tab: PostTab) => void;
}

/** What the weekend post still needs before the first post, and where it is fixed. */
export function SetupList({ setup, isAdmin, onOpenTab }: SetupListProps) {
  const items = setupItems(setup, isAdmin);
  const done = items.filter((item) => item.done).length;
  if (done === items.length) {
    return (
      <Panel>
        <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
          <SectionTitle as="h2">{calendarTexts.setupAllDone}</SectionTitle>
          <ul className="flex flex-wrap gap-2">
            {items.map(({ name }) => (
              <li key={name}>
                <Badge tone="primary">
                  <span className="inline-flex items-center gap-1">
                    <Check size={12} />
                    {name}
                  </span>
                </Badge>
              </li>
            ))}
          </ul>
        </div>
      </Panel>
    );
  }
  return (
    <Panel>
      <div className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1">
        <SectionTitle>{calendarTexts.setupTitle}</SectionTitle>
        <p className="text-muted">{calendarTexts.setupDone(done)}</p>
      </div>
      <ul className="grid gap-x-6 gap-y-5 sm:grid-cols-2 lg:grid-cols-4">
        {items.map(({ name, done, said, fix }) => (
          <li key={name} className="flex flex-col items-start gap-1">
            <span className="font-[650]">{name}</span>
            <p className="flex gap-2">
              <span className={`mt-1 shrink-0 ${done ? "text-primary-ink" : "text-danger"}`}>
                {done ? <Check size={16} /> : <TriangleAlert size={16} />}
              </span>
              <span>{said}</span>
            </p>
            {fix && <FixOf fix={fix} onOpenTab={onOpenTab} />}
          </li>
        ))}
      </ul>
    </Panel>
  );
}

function FixOf({ fix, onOpenTab }: { fix: Fix; onOpenTab: (tab: PostTab) => void }) {
  if ("note" in fix) return <p className="text-muted">{fix.note}</p>;
  if ("href" in fix) {
    return (
      <a href={fix.href} className={`${buttonClass("quiet", "sm")} -ml-3 no-underline`}>
        {fix.label}
      </a>
    );
  }
  return (
    <div className="-ml-3">
      <Button variant="quiet" size="sm" onClick={() => onOpenTab(fix.tab)}>
        {fix.label}
      </Button>
    </div>
  );
}
