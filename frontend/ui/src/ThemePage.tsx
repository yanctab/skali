// The panel's colours, logo and background. The preview is styled by the same mapping as the panel,
// and the server says which colours it refuses.

import { ApiError, type Theme, type ThemeChange } from "@skali/client";
import { Button, FormField, Message, PageLayout, TextInput } from "@skali/kit";
import { useEffect, useState, type ChangeEvent, type CSSProperties, type FormEvent } from "react";
import { client } from "./client";
import { imageProblem, imageTypes, type ImageKind } from "./imageFile";
import { applyTheme, theme, useLogo } from "./theme";
import { presets, themeVars } from "./themeVars";

type Part = Exclude<keyof ThemeChange, "background">;
type Draft = Record<Part, string>;

const labels: Record<Part, string> = {
  hero: "Dark surface (hero)",
  accent: "Accent",
  primary: "Primary",
  secondary: "Secondary",
  page: "Page background",
};

const parts = Object.keys(labels) as Part[];

/** The colours as the panel has them: the stored ones, or else the defaults. */
function shownColours(stored: Theme): Draft {
  return {
    hero: stored.hero ?? theme.colors.hero,
    accent: stored.accent ?? theme.colors.accent,
    primary: stored.primary ?? theme.colors.primary,
    secondary: stored.secondary ?? theme.colors.secondary,
    page: stored.page ?? theme.colors.page,
  };
}

/** A colour not yet fully typed is left at its default in the preview. */
function previewed(draft: Draft, stored: Theme): Theme {
  const valid = (colour: string) => (/^#[0-9a-f]{6}$/i.test(colour) ? colour : null);
  return {
    hero: valid(draft.hero),
    accent: valid(draft.accent),
    primary: valid(draft.primary),
    secondary: valid(draft.secondary),
    page: valid(draft.page),
    logo: null,
    background: stored.background,
    background_image: stored.background_image,
  };
}

/** Why the server refused the colours, by its reason. */
const refusals: Record<string, string> = Object.fromEntries(
  parts.flatMap((part) => [
    [`invalid_colour_${part}`, `${labels[part]}: write the colour as # and six hex digits.`],
    [`low_contrast_${part}`, `${labels[part]}: text on this colour would be hard to read.`],
  ]),
);

function Preview({ draft, stored }: { draft: Draft; stored: Theme }) {
  return (
    <div
      aria-label="Preview"
      role="group"
      style={themeVars(previewed(draft, stored), theme.colors) as CSSProperties}
      className="overflow-hidden rounded-2xl border border-text/20"
    >
      <div className="surface-dark hero-glow p-6">
        <p className="mb-4 font-display text-2xl font-extrabold">Text on the dark surface</p>
        <span className="inline-block rounded-full bg-accent px-4 py-2 font-semibold text-on-accent">
          Accent
        </span>
      </div>
      <div className="flex flex-wrap gap-3 bg-page p-6 text-text">
        <span className="inline-block rounded-full bg-primary px-4 py-2 font-semibold text-on-primary">
          Primary
        </span>
        <span className="inline-block rounded-full bg-secondary px-4 py-2 font-semibold text-on-secondary">
          Secondary
        </span>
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
    <section className="mb-8 flex flex-col items-start gap-3">
      <h2 className="font-display text-xl font-extrabold">Logo</h2>
      <p>Shown in the menu bar and as the browser tab's icon.</p>
      <img src={logo} alt="Current logo" className="size-16 object-contain" />
      <FormField label="Upload a PNG, WebP or JPEG of at most 1 MB">
        <input
          type="file"
          accept={imageTypes.join(",")}
          disabled={waiting}
          onChange={chosen((file) => client.uploadLogo(file), "Logo uploaded.")}
        />
      </FormField>
      {uploaded && (
        <Button
          variant="outline"
          disabled={waiting}
          onClick={() => void send(() => client.removeLogo(), "Logo removed.")}
        >
          Remove logo
        </Button>
      )}
      {message && <Message>{message}</Message>}
      <p role="status">{done}</p>
    </section>
  );
}

/** Plain or image is saved as it is chosen. */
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
    <section className="mb-8 flex flex-col items-start gap-3">
      <h2 className="font-display text-xl font-extrabold">Background</h2>
      <p>What is behind the panel. An image is shown under a veil of the hero colour.</p>
      <div role="radiogroup" aria-label="Background" className="flex flex-wrap gap-4">
        {(["plain", "image"] as const).map((background) => (
          <label key={background} className="flex items-center gap-2">
            <input
              type="radio"
              name="background"
              checked={stored.background === background}
              disabled={waiting || (background === "image" && !uploaded)}
              onChange={() =>
                void send(() => client.updateTheme({ background }), "Background saved.")
              }
            />
            {background === "plain" ? "Plain" : "Image"}
          </label>
        ))}
      </div>
      <FormField label="Upload a PNG, WebP or JPEG of at most 2 MB">
        <input
          type="file"
          accept={imageTypes.join(",")}
          disabled={waiting}
          onChange={chosen((file) => client.uploadBackgroundImage(file), "Image uploaded.")}
        />
      </FormField>
      {uploaded && (
        <Button
          variant="outline"
          disabled={waiting}
          onClick={() => void send(() => client.removeBackgroundImage(), "Image removed.")}
        >
          Remove image
        </Button>
      )}
      {message && <Message>{message}</Message>}
      <p role="status">{done}</p>
    </section>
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
      {stored && (
        <LogoSettings
          uploaded={stored.logo !== null}
          onChange={async () => void (await takeOver())}
        />
      )}
      {stored && (
        <BackgroundSettings stored={stored} onChange={async () => void (await takeOver())} />
      )}
      {draft && (
        <div className="grid gap-8 lg:grid-cols-2">
          <form onSubmit={save} className="flex flex-col gap-4">
            <div role="group" aria-label="Start from" className="flex flex-wrap gap-2">
              {presets.map(({ name, hero, accent }) => (
                <Button key={name} variant="outline" onClick={() => choose({ hero, accent })}>
                  {name}
                </Button>
              ))}
            </div>
            {parts.map((part) => (
              <FormField key={part} label={labels[part]}>
                <TextInput
                  value={draft[part]}
                  onChange={(event) => choose({ [part]: event.target.value.trim() })}
                  maxLength={7}
                  spellCheck={false}
                  autoCapitalize="none"
                />
              </FormField>
            ))}
            {message && <Message>{message}</Message>}
            <div className="flex flex-wrap items-center gap-3">
              <Button type="submit" disabled={waiting}>
                Save
              </Button>
              <Button
                variant="outline"
                disabled={waiting}
                onClick={() => void send(() => client.resetTheme())}
              >
                Reset to defaults
              </Button>
              {/* Always there, so that screen readers notice when it gets its text */}
              <p role="status">{saved && "Saved."}</p>
            </div>
          </form>
          <Preview draft={draft} stored={stored!} />
        </div>
      )}
      {!draft && message && <Message>{message}</Message>}
    </PageLayout>
  );
}
