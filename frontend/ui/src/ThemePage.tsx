// The panel's colours, logo and background. The sample is styled by the same mapping as the panel,
// and the server says which colours it refuses.

import { ApiError, type Theme, type ThemeChange } from "@skali/client";
import {
  ArrowLink,
  Badge,
  Button,
  Card,
  Eyebrow,
  FormField,
  IconChip,
  Message,
  PageLayout,
  Panel,
  SectionTitle,
  Switch,
  TextInput,
} from "@skali/kit";
import { ArrowRight, BookOpen, CalendarDays, FileText, Users } from "lucide-react";
import { useEffect, useState, type ChangeEvent, type CSSProperties, type FormEvent } from "react";
import { client } from "./client";
import { imageProblem, imageTypes, type ImageKind } from "./imageFile";
import { applyTheme, useLogo } from "./theme";
import { fromPreset, sampleVars, shownColours, type Draft, type Part } from "./themeDraft";
import { presets } from "./themeVars";

const labels: Record<Part, string> = {
  hero: "Dark surface (hero)",
  accent: "Accent",
  primary: "Primary",
  secondary: "Secondary",
  page: "Page background",
};

/** What each picker colours, so that the admin knows where to look in the sample. */
const hints: Record<Part, string> = {
  hero: "The menu bar and the panel.",
  accent: "What stands out on the dark surface.",
  primary: "Main buttons and links.",
  secondary: "A second highlight.",
  page: "Behind admin and form pages.",
};

const parts = Object.keys(labels) as Part[];

/** Why the server refused the colours, by its reason. */
export const refusals: Record<string, string> = {
  ...Object.fromEntries(
    parts.flatMap((part) => [
      [`invalid_colour_${part}`, `${labels[part]}: write the colour as # and six hex digits.`],
      [`low_contrast_${part}`, `${labels[part]}: text on this colour would be hard to read.`],
    ]),
  ),
  low_contrast_accent_on_hero: `${labels.accent} and ${labels.hero}: text in the accent colour would be hard to read on the dark surface.`,
};

// The Card and the Panel answer to the pointer in a link or a button. The
// sample's buttons lead nowhere
const cardButton = "block h-full w-full cursor-pointer rounded-tile text-left";
const panelButton = "block h-full w-full cursor-pointer rounded-panel";

/**
 * The kit on both surfaces in the colours being edited, saved or not. It holds
 * nothing that does anything: it is there to be looked at and pointed at.
 */
export function ThemeSample({ draft, stored }: { draft: Draft; stored: Theme }) {
  return (
    <div
      aria-label="Sample"
      role="group"
      style={sampleVars(draft, stored) as CSSProperties}
      // The focus ring too follows the colour being edited
      className="overflow-hidden rounded-3xl ring-1 ring-text/15 [--focus-color:var(--theme-primary)]"
    >
      <div className="surface-dark hero-glow flex flex-col gap-10 px-6 py-10 sm:px-10 sm:py-14">
        <div className="flex flex-col items-start gap-5">
          <Eyebrow on="dark">Spring season</Eyebrow>
          <p className="max-w-[14em] font-display text-[clamp(2.25rem,5vw,3.75rem)] leading-none font-extrabold tracking-tight text-balance">
            Everything the club needs, in one place
          </p>
          <div className="flex flex-wrap gap-3">
            <Button variant="accent" size="lg" trailingIcon={<ArrowRight className="size-5" />}>
              Join the club
            </Button>
            <Button variant="ghost" size="lg">
              See the calendar
            </Button>
          </div>
        </div>
        <ul className="grid gap-3 sm:grid-cols-3">
          <li>
            <button type="button" className={cardButton}>
              <Card
                icon={<CalendarDays size={18} />}
                title="Calendar"
                description="Meetings and match days."
                sign={<ArrowRight size={18} />}
              />
            </button>
          </li>
          <li>
            <button type="button" className={cardButton}>
              <Card
                icon={<FileText size={18} />}
                title="Minutes"
                description="What the board decided."
                sign={<ArrowRight size={18} />}
              />
            </button>
          </li>
          <li>
            <Card
              icon={<BookOpen size={18} />}
              title="Archive"
              description="Papers from earlier years."
              status="Switched off"
              switchedOff
            />
          </li>
        </ul>
      </div>
      <div className="flex flex-col gap-6 bg-page px-6 py-10 text-text sm:px-10">
        <div className="flex flex-wrap items-end justify-between gap-4">
          <div className="flex flex-col gap-1">
            <Eyebrow>Members</Eyebrow>
            <SectionTitle as="h3">Who does what this spring</SectionTitle>
          </div>
          <ArrowLink href="#" onClick={(event) => event.preventDefault()}>
            All members
          </ArrowLink>
        </div>
        <div className="grid gap-4 md:grid-cols-3">
          <button type="button" className={panelButton}>
            <Panel clickable>
              <IconChip>
                <Users size={20} />
              </IconChip>
              <span className="font-semibold">The board</span>
              <span className="flex flex-wrap gap-1.5">
                <Badge tone="primary">Admin</Badge>
                <Badge>5 members</Badge>
              </span>
            </Panel>
          </button>
          <button type="button" className={panelButton}>
            <Panel clickable>
              <IconChip tone="secondary">
                <CalendarDays size={20} />
              </IconChip>
              <span className="font-semibold">Event crew</span>
              <span className="flex flex-wrap gap-1.5">
                <Badge tone="secondary">Volunteers</Badge>
                <Badge tone="accent">New</Badge>
                <Badge tone="danger">Disabled</Badge>
              </span>
            </Panel>
          </button>
          <Panel>
            <FormField label="Name of the meeting" hint="As members will see it.">
              <TextInput placeholder="Annual meeting" />
            </FormField>
          </Panel>
        </div>
        <div className="flex flex-wrap items-center gap-3">
          <Button>Save meeting</Button>
          <Button variant="secondary">Invite member</Button>
          <Button variant="quiet">Cancel</Button>
          <Button variant="danger">Delete meeting</Button>
        </div>
      </div>
    </div>
  );
}

/** Why an image or a background was refused, by the reason. */
const imageRefusals: Record<ImageKind, Record<string, string>> = {
  logo: {
    unsupported_image: "The logo must be a PNG, WebP or JPEG image.",
    image_too_large: "The logo may be at most 1 MB.",
  },
  background: {
    unsupported_image: "The background must be a PNG, WebP or JPEG image.",
    image_too_large: "The background may be at most 2 MB.",
    no_background_image: "Upload an image first.",
  },
};

/** The changes of one of the images, and what to say about them. */
function useImageChange(kind: ImageKind, onChange: () => Promise<void>) {
  const [message, setMessage] = useState<string | null>(null);
  const [done, setDone] = useState<string | null>(null);
  const [waiting, setWaiting] = useState(false);

  async function send(write: () => Promise<void>, said: string) {
    setMessage(null);
    setDone(null);
    setWaiting(true);
    try {
      await write();
      await onChange();
      setDone(said);
    } catch (error) {
      const reason = error instanceof ApiError ? error.reason : null;
      setMessage(imageRefusals[kind][reason ?? ""] ?? `Could not change the ${kind}. Try again.`);
    } finally {
      setWaiting(false);
    }
  }

  /** A chosen file is uploaded at once: there is nothing more to fill in. */
  function chosen(write: (file: File) => Promise<void>, said: string) {
    return (event: ChangeEvent<HTMLInputElement>) => {
      const input = event.target;
      const file = input.files?.[0];
      // So that choosing the same file again is a change too
      input.value = "";
      if (!file) {
        return;
      }
      const problem = imageProblem(kind, file);
      if (problem) {
        setDone(null);
        setMessage(imageRefusals[kind][problem]);
        return;
      }
      void send(() => write(file), said);
    };
  }

  return { message, done, waiting, send, chosen };
}

function LogoSettings({
  uploaded,
  onChange,
}: {
  uploaded: boolean;
  onChange: () => Promise<void>;
}) {
  const logo = useLogo();
  const { message, done, waiting, send, chosen } = useImageChange("logo", onChange);

  return (
    <Panel>
      <SectionTitle>Logo</SectionTitle>
      <p>Shown in the menu bar and as the browser tab's icon.</p>
      <img src={logo} alt="Current logo" className="size-16 object-contain" />
      <FormField label="Upload a logo" hint="PNG, WebP or JPEG, at most 1 MB.">
        <TextInput
          type="file"
          accept={imageTypes.join(",")}
          disabled={waiting}
          onChange={chosen((file) => client.uploadLogo(file), "Logo uploaded.")}
        />
      </FormField>
      {uploaded && (
        <div>
          <Button
            variant="quiet"
            disabled={waiting}
            onClick={() => void send(() => client.removeLogo(), "Logo removed.")}
          >
            Remove logo
          </Button>
        </div>
      )}
      {message && <Message>{message}</Message>}
      <p role="status">{done}</p>
    </Panel>
  );
}

/** The switch is saved as it is flipped. */
function BackgroundSettings({
  stored,
  onChange,
}: {
  stored: Theme;
  onChange: () => Promise<void>;
}) {
  const { message, done, waiting, send, chosen } = useImageChange("background", onChange);
  const uploaded = stored.background_image !== null;

  return (
    <Panel>
      <SectionTitle>Background</SectionTitle>
      <p>What is behind the panel. An image is shown under a veil of the hero colour.</p>
      <Switch
        label="Show the image behind the panel"
        checked={stored.background === "image"}
        disabled={waiting || !uploaded}
        onChange={(event) => {
          const background = event.target.checked ? "image" : "plain";
          void send(() => client.updateTheme({ background }), "Background saved.");
        }}
      />
      <FormField label="Upload a background image" hint="PNG, WebP or JPEG, at most 2 MB.">
        <TextInput
          type="file"
          accept={imageTypes.join(",")}
          disabled={waiting}
          onChange={chosen((file) => client.uploadBackgroundImage(file), "Image uploaded.")}
        />
      </FormField>
      {uploaded && (
        <div>
          <Button
            variant="quiet"
            disabled={waiting}
            onClick={() => void send(() => client.removeBackgroundImage(), "Image removed.")}
          >
            Remove image
          </Button>
        </div>
      )}
      {message && <Message>{message}</Message>}
      <p role="status">{done}</p>
    </Panel>
  );
}

export function ThemePage() {
  // What is stored, as far as this page knows; null until it is loaded
  const [stored, setStored] = useState<Theme | null>(null);
  const [draft, setDraft] = useState<Draft | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const [saved, setSaved] = useState(false);
  const [waiting, setWaiting] = useState(false);

  /** Takes over what the server has, on the whole document and as stored here. */
  async function takeOver() {
    const now = await client.theme();
    applyTheme(document.documentElement, now);
    setStored(now);
    return now;
  }

  /** The colours being edited too. An image change leaves them as they are. */
  async function load() {
    setDraft(shownColours(await takeOver()));
  }

  useEffect(() => {
    load().catch(() => setMessage("Could not load the theme. Reload the page."));
  }, []);

  async function send(write: () => Promise<void>) {
    setMessage(null);
    setSaved(false);
    setWaiting(true);
    try {
      await write();
      await load();
      setSaved(true);
    } catch (error) {
      const reason = error instanceof ApiError ? error.reason : null;
      setMessage(refusals[reason ?? ""] ?? "Could not save the theme. Try again.");
    } finally {
      setWaiting(false);
    }
  }

  function save(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const before = shownColours(stored!);
    const change: ThemeChange = {};
    for (const part of parts) {
      if (draft![part] !== before[part]) {
        change[part] = draft![part];
      }
    }
    void send(() => client.updateTheme(change));
  }

  function choose(colours: Partial<Draft>) {
    setDraft((now) => ({ ...now!, ...colours }));
    setSaved(false);
  }

  return (
    <PageLayout title="Theme">
      <div className="flex flex-col gap-8">
        {draft && (
          <>
            <Panel>
              <SectionTitle>Colours</SectionTitle>
              <form onSubmit={save} className="flex flex-col gap-5">
                <div
                  role="group"
                  aria-label="Start from"
                  className="flex flex-wrap items-center gap-1"
                >
                  <span className="mr-2 font-semibold">Start from</span>
                  {presets.map((preset) => (
                    <Button
                      key={preset.name}
                      variant="quiet"
                      onClick={() => choose(fromPreset(preset))}
                    >
                      {preset.name}
                    </Button>
                  ))}
                </div>
                <div className="grid items-start gap-4 sm:grid-cols-2 lg:grid-cols-5">
                  {parts.map((part) => (
                    <FormField key={part} label={labels[part]} hint={hints[part]}>
                      <TextInput
                        value={draft[part]}
                        onChange={(event) => choose({ [part]: event.target.value.trim() })}
                        maxLength={7}
                        spellCheck={false}
                        autoCapitalize="none"
                      />
                    </FormField>
                  ))}
                </div>
                {message && <Message>{message}</Message>}
                <div className="flex flex-wrap items-center gap-3">
                  <Button type="submit" disabled={waiting}>
                    Save
                  </Button>
                  <Button
                    variant="quiet"
                    disabled={waiting}
                    onClick={() => void send(() => client.resetTheme())}
                  >
                    Reset to defaults
                  </Button>
                  {/* Always there, so that screen readers notice when it gets its text */}
                  <p role="status">{saved && "Saved."}</p>
                </div>
              </form>
            </Panel>
            <ThemeSample draft={draft} stored={stored!} />
          </>
        )}
        {!draft && message && <Message>{message}</Message>}
        {stored && (
          <div className="grid grid-cols-1 items-start gap-8 md:grid-cols-2">
            <LogoSettings
              uploaded={stored.logo !== null}
              onChange={async () => void (await takeOver())}
            />
            <BackgroundSettings stored={stored} onChange={async () => void (await takeOver())} />
          </div>
        )}
      </div>
    </PageLayout>
  );
}
