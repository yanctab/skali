// The panel's colours. The preview is styled by the same mapping as the panel,
// and the server says which colours it refuses.

import { ApiError, type Theme, type ThemeChange } from "@skali/client";
import { Button, FormField, Message, PageLayout, TextInput } from "@skali/kit";
import { useEffect, useState, type CSSProperties, type FormEvent } from "react";
import { client } from "./client";
import { applyTheme, theme } from "./theme";
import { presets, themeVars } from "./themeVars";

type Part = keyof ThemeChange;
type Draft = Record<Part, string>;

const labels: Record<Part, string> = {
  hero: "Dark surface (hero)",
  accent: "Accent",
  primary: "Primary",
};

const parts = Object.keys(labels) as Part[];

/** The colours as the panel has them: the stored ones, or else the defaults. */
function shownColours(stored: Theme): Draft {
  return {
    hero: stored.hero ?? theme.colors.hero,
    accent: stored.accent ?? theme.colors.accent,
    primary: stored.primary ?? theme.colors.primary,
  };
}

/** A colour not yet fully typed is left at its default in the preview. */
function previewed(draft: Draft): Theme {
  const valid = (colour: string) => (/^#[0-9a-f]{6}$/i.test(colour) ? colour : null);
  return {
    hero: valid(draft.hero),
    accent: valid(draft.accent),
    primary: valid(draft.primary),
    logo: null,
  };
}

/** Why the server refused the colours, by its reason. */
const refusals: Record<string, string> = Object.fromEntries(
  parts.flatMap((part) => [
    [`invalid_colour_${part}`, `${labels[part]}: write the colour as # and six hex digits.`],
    [`low_contrast_${part}`, `${labels[part]}: text on this colour would be hard to read.`],
  ]),
);

function Preview({ draft }: { draft: Draft }) {
  return (
    <div
      aria-label="Preview"
      role="group"
      style={themeVars(previewed(draft), theme.colors) as CSSProperties}
      className="overflow-hidden rounded-2xl border border-text/20"
    >
      <div className="surface-dark hero-glow p-6">
        <p className="mb-4 font-display text-2xl font-extrabold">Text on the dark surface</p>
        <span className="inline-block rounded-full bg-accent px-4 py-2 font-semibold text-on-accent">
          Accent
        </span>
      </div>
      <div className="surface-light p-6">
        <span className="inline-block rounded-full bg-primary px-4 py-2 font-semibold text-on-primary">
          Primary
        </span>
      </div>
    </div>
  );
}

export function ThemePage() {
  // What is stored, as far as this page knows; null until it is loaded
  const [stored, setStored] = useState<Theme | null>(null);
  const [draft, setDraft] = useState<Draft | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const [saved, setSaved] = useState(false);
  const [waiting, setWaiting] = useState(false);

  /** Takes over what the server has, on this page and on the whole document. */
  async function load() {
    const now = await client.theme();
    applyTheme(document.documentElement, now);
    setStored(now);
    setDraft(shownColours(now));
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
          <Preview draft={draft} />
        </div>
      )}
      {!draft && message && <Message>{message}</Message>}
    </PageLayout>
  );
}
