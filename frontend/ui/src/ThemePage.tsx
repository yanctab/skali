// The panel's colours, logo and background. The sample is styled by the same mapping as the panel,
// and the server says which colours it refuses.

import { ApiError, type Theme } from "@skali/client";
import {
  ArrowLink,
  Badge,
  Button,
  Card,
  cardTargetClass,
  Eyebrow,
  FormField,
  Hero,
  IconChip,
  Message,
  PageLayout,
  Panel,
  panelTargetClass,
  Preview,
  SectionTitle,
  Switch,
  TextInput,
  TileGrid,
  focusWhenGone,
} from "@skali/kit";
import {
  ArrowRight,
  BookOpen,
  CalendarDays,
  FileText,
  Image,
  Palette,
  Users,
  Wallpaper,
} from "lucide-react";
import { useEffect, useState, type ChangeEvent, type CSSProperties, type FormEvent } from "react";
import { client } from "./client";
import { imageProblem, imageTypes, type ImageKind } from "./imageFile";
import { themeTexts } from "./texts/theme";
import { applyTheme, theme, useLogo } from "./theme";
import {
  changedColours,
  defaultColours,
  fromPreset,
  sampleVars,
  shownColours,
  type Draft,
  type Part,
} from "./themeDraft";
import { presets } from "./themeVars";

/** The presets' names on their buttons. Asked when shown, like every text here. */
const presetNames: Record<(typeof presets)[number]["id"], () => string> = {
  blue: () => themeTexts.presetBlue,
  green: () => themeTexts.presetGreen,
  plum: () => themeTexts.presetPlum,
  wine: () => themeTexts.presetWine,
};

/** The pickers' names, in the order they are shown. */
const labels: Record<Part, () => string> = {
  hero: () => themeTexts.hero,
  accent: () => themeTexts.accent,
  primary: () => themeTexts.primary,
  secondary: () => themeTexts.secondary,
  page: () => themeTexts.page,
};

/** What each picker colours, so that the admin knows where to look in the sample. */
const hints: Record<Part, () => string> = {
  hero: () => themeTexts.heroHint,
  accent: () => themeTexts.accentHint,
  primary: () => themeTexts.primaryHint,
  secondary: () => themeTexts.secondaryHint,
  page: () => themeTexts.pageHint,
};

const parts = Object.keys(labels) as Part[];

/** Why the server refused the colours, by its reason. */
export const refusals: Record<string, () => string> = {
  ...Object.fromEntries(
    parts.flatMap((part) => [
      [`invalid_colour_${part}`, () => themeTexts.invalidColour(labels[part]())],
      [`low_contrast_${part}`, () => themeTexts.lowContrast(labels[part]())],
    ]),
  ),
  low_contrast_accent_on_hero: () =>
    themeTexts.lowContrastAccentOnHero(labels.accent(), labels.hero()),
};

/**
 * The kit on both surfaces in the colours being edited, saved or not. It holds
 * nothing that does anything: it is there to be looked at and pointed at.
 */
export function ThemeSample({ draft, stored }: { draft: Draft; stored: Theme }) {
  return (
    <Preview label={themeTexts.sample} style={sampleVars(draft, stored) as CSSProperties}>
      <div className="surface-dark panel-glow flex flex-col gap-9 px-4 py-9 sm:px-6">
        <Hero as="p" eyebrow={themeTexts.sampleEyebrow} title={themeTexts.sampleTitle}>
          <Button variant="accent" size="lg" trailingIcon={<ArrowRight className="size-5" />}>
            {themeTexts.sampleJoin}
          </Button>
          <Button variant="ghost" size="lg">
            {themeTexts.sampleSeeCalendar}
          </Button>
        </Hero>
        <TileGrid>
          <li>
            <button type="button" className={cardTargetClass}>
              <Card
                icon={<CalendarDays size={18} />}
                title={themeTexts.sampleCalendar}
                description={themeTexts.sampleCalendarDescription}
                sign={<ArrowRight size={18} />}
              />
            </button>
          </li>
          <li>
            <button type="button" className={cardTargetClass}>
              <Card
                icon={<FileText size={18} />}
                title={themeTexts.sampleMinutes}
                description={themeTexts.sampleMinutesDescription}
                sign={<ArrowRight size={18} />}
              />
            </button>
          </li>
          <li>
            <Card
              icon={<BookOpen size={18} />}
              title={themeTexts.sampleArchive}
              description={themeTexts.sampleArchiveDescription}
              status={themeTexts.sampleSwitchedOff}
              switchedOff
            />
          </li>
        </TileGrid>
      </div>
      <div className="flex flex-col gap-6 bg-page px-6 py-10 text-text sm:px-10">
        <div className="flex flex-wrap items-end justify-between gap-4">
          <div className="flex flex-col gap-1">
            <Eyebrow>{themeTexts.sampleMembers}</Eyebrow>
            <SectionTitle as="h3">{themeTexts.sampleWhoDoesWhat}</SectionTitle>
          </div>
          <ArrowLink href="#" onClick={(event) => event.preventDefault()}>
            {themeTexts.sampleAllMembers}
          </ArrowLink>
        </div>
        <div className="grid gap-4 md:grid-cols-3">
          <button type="button" className={panelTargetClass}>
            <Panel clickable>
              <IconChip>
                <Users size={20} />
              </IconChip>
              <span className="font-semibold">{themeTexts.sampleBoard}</span>
              <span className="flex flex-wrap gap-1.5">
                <Badge tone="primary">{themeTexts.sampleAdmin}</Badge>
                <Badge>{themeTexts.sampleMemberCount}</Badge>
              </span>
            </Panel>
          </button>
          <button type="button" className={panelTargetClass}>
            <Panel clickable>
              <IconChip tone="secondary">
                <CalendarDays size={20} />
              </IconChip>
              <span className="font-semibold">{themeTexts.sampleEventCrew}</span>
              <span className="flex flex-wrap gap-1.5">
                <Badge tone="secondary">{themeTexts.sampleVolunteers}</Badge>
                <Badge tone="accent">{themeTexts.sampleNew}</Badge>
                <Badge tone="danger">{themeTexts.sampleDisabled}</Badge>
              </span>
            </Panel>
          </button>
          <Panel>
            <FormField label={themeTexts.sampleMeetingName} hint={themeTexts.sampleMeetingHint}>
              <TextInput placeholder={themeTexts.sampleMeetingPlaceholder} />
            </FormField>
          </Panel>
        </div>
        <div className="flex flex-wrap items-center gap-3">
          <Button>{themeTexts.sampleSaveMeeting}</Button>
          <Button variant="secondary">{themeTexts.sampleInviteMember}</Button>
          <Button variant="quiet">{themeTexts.sampleCancel}</Button>
          <Button variant="danger">{themeTexts.sampleDeleteMeeting}</Button>
        </div>
      </div>
    </Preview>
  );
}

/** Why an image or a background was refused, by the reason. */
const imageRefusals: Record<ImageKind, Record<string, () => string>> = {
  logo: {
    unsupported_image: () => themeTexts.logoUnsupported,
    image_too_large: () => themeTexts.logoTooLarge,
  },
  background: {
    unsupported_image: () => themeTexts.backgroundUnsupported,
    image_too_large: () => themeTexts.backgroundTooLarge,
    no_background_image: () => themeTexts.noBackgroundImage,
  },
};

/** What to say when the server gives no account of a failed change. */
const imageFailures: Record<ImageKind, () => string> = {
  logo: () => themeTexts.logoFailed,
  background: () => themeTexts.backgroundFailed,
};

/** A Remove button goes with its image: the field above takes the focus. */
function keepOnFileField(button: HTMLElement) {
  const panel = button.parentElement?.parentElement;
  focusWhenGone(button, () => [panel?.querySelector('input[type="file"]')]);
}

/** The changes of one of the images, and what to say about them. */
function useImageChange(kind: ImageKind, onChange: () => Promise<void>) {
  const [message, setMessage] = useState<string | null>(null);
  const [done, setDone] = useState<string | null>(null);
  const [waiting, setWaiting] = useState(false);

  async function send(write: () => Promise<void>, said: string) {
    // The switch can still be pressed while a change is saved
    if (waiting) {
      return;
    }
    setMessage(null);
    setDone(null);
    setWaiting(true);
    try {
      await write();
      await onChange();
      setDone(said);
    } catch (error) {
      const reason = error instanceof ApiError ? error.reason : null;
      setMessage((imageRefusals[kind][reason ?? ""] ?? imageFailures[kind])());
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
        setMessage(imageRefusals[kind][problem]());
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
      <SectionTitle icon={<Image size={20} />}>{themeTexts.logo}</SectionTitle>
      <p>{themeTexts.logoText}</p>
      <img src={logo} alt={themeTexts.currentLogo} className="size-16 object-contain" />
      <FormField label={themeTexts.uploadLogo} hint={themeTexts.logoHint}>
        <TextInput
          type="file"
          accept={imageTypes.join(",")}
          aria-disabled={waiting}
          onChange={chosen((file) => client.uploadLogo(file), themeTexts.logoUploaded)}
        />
      </FormField>
      {uploaded && (
        <div>
          <Button
            variant="quiet"
            aria-disabled={waiting}
            onClick={(event) => {
              keepOnFileField(event.currentTarget);
              void send(() => client.removeLogo(), themeTexts.logoRemoved);
            }}
          >
            {themeTexts.removeLogo}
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
      <SectionTitle icon={<Wallpaper size={20} />}>{themeTexts.background}</SectionTitle>
      <p>{themeTexts.backgroundText}</p>
      <Switch
        label={themeTexts.showImage}
        checked={stored.background === "image"}
        disabled={!uploaded}
        aria-disabled={waiting}
        onChange={(event) => {
          const background = event.target.checked ? "image" : "plain";
          void send(() => client.updateTheme({ background }), themeTexts.backgroundSaved);
        }}
      />
      <FormField label={themeTexts.uploadImage} hint={themeTexts.imageHint}>
        <TextInput
          type="file"
          accept={imageTypes.join(",")}
          aria-disabled={waiting}
          onChange={chosen((file) => client.uploadBackgroundImage(file), themeTexts.imageUploaded)}
        />
      </FormField>
      {uploaded && (
        <div>
          <Button
            variant="quiet"
            aria-disabled={waiting}
            onClick={(event) => {
              keepOnFileField(event.currentTarget);
              void send(() => client.removeBackgroundImage(), themeTexts.imageRemoved);
            }}
          >
            {themeTexts.removeImage}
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
  // What the last write of the colours did
  const [done, setDone] = useState<string | null>(null);
  const [undoable, setUndoable] = useState(false);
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
    setUndoable(await client.canUndoTheme());
  }

  useEffect(() => {
    load().catch(() => setMessage(themeTexts.loadFailed));
  }, []);

  async function send(write: () => Promise<void>, said: string) {
    setMessage(null);
    setDone(null);
    setWaiting(true);
    try {
      await write();
      await load();
      setDone(said);
    } catch (error) {
      const reason = error instanceof ApiError ? error.reason : null;
      setMessage(refusals[reason ?? ""]?.() ?? themeTexts.saveFailed);
    } finally {
      setWaiting(false);
    }
  }

  function save(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const change = changedColours(stored!, draft!);
    void send(() => client.updateTheme(change), themeTexts.saved);
  }

  function choose(colours: Partial<Draft>) {
    setDraft((now) => ({ ...now!, ...colours }));
    setDone(null);
  }

  return (
    <PageLayout title={themeTexts.title} lead={themeTexts.lead}>
      <div className="flex flex-col gap-5">
        {draft && (
          <>
            <Panel>
              <SectionTitle icon={<Palette size={20} />}>{themeTexts.colours}</SectionTitle>
              <form onSubmit={save} className="flex flex-col gap-5">
                <div
                  role="group"
                  aria-label={themeTexts.startFrom}
                  className="flex flex-wrap items-center gap-1"
                >
                  <span className="mr-2 font-semibold">{themeTexts.startFrom}</span>
                  {presets.map((preset) => (
                    <Button
                      key={preset.id}
                      variant="quiet"
                      onClick={() => choose(fromPreset(preset))}
                    >
                      {presetNames[preset.id]()}
                    </Button>
                  ))}
                </div>
                <div className="grid items-start gap-4 sm:grid-cols-2 lg:grid-cols-5">
                  {parts.map((part) => (
                    <FormField key={part} label={labels[part]()} hint={hints[part]()}>
                      <TextInput
                        value={draft[part] ?? theme.colors[part]}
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
                  <Button type="submit" aria-disabled={waiting}>
                    {themeTexts.save}
                  </Button>
                  {/* Only fills in the form, as a preset does: Save stores it */}
                  {/* Not while a write is under way: its answer refills the form */}
                  <Button
                    variant="quiet"
                    aria-disabled={waiting}
                    onClick={() => choose(defaultColours())}
                  >
                    {themeTexts.reset}
                  </Button>
                  {undoable && (
                    <Button
                      variant="quiet"
                      aria-disabled={waiting}
                      onClick={(event) => {
                        // Gone when there is nothing more to undo
                        const form = event.currentTarget.form;
                        focusWhenGone(event.currentTarget, () => [
                          form?.querySelector('button[type="submit"]'),
                        ]);
                        void send(() => client.undoTheme(), themeTexts.undone);
                      }}
                    >
                      {themeTexts.undo}
                    </Button>
                  )}
                  {/* Always there, so that screen readers notice when it gets its text */}
                  <p role="status">{done}</p>
                </div>
              </form>
            </Panel>
            <ThemeSample draft={draft} stored={stored!} />
          </>
        )}
        {!draft && message && <Message>{message}</Message>}
        {stored && (
          <div className="grid grid-cols-1 items-start gap-5 md:grid-cols-2">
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
