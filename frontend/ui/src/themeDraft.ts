// The colours of the Theme page's pickers, while they are being edited. Pure,
// so that it is tested without a page.

import type { Theme, ThemeChange } from "@skali/client";
import { theme } from "./theme";
import { presets, themeVars } from "./themeVars";

export type Part = Exclude<keyof ThemeChange, "background">;
/** A `null` colour is skali's default, as a reset asks for it. */
export type Draft = Record<Part, string | null>;

/** The colours as the panel has them: the stored ones, or else the defaults. */
export function shownColours(stored: Theme): Record<Part, string> {
  return {
    hero: stored.hero ?? theme.colors.hero,
    accent: stored.accent ?? theme.colors.accent,
    primary: stored.primary ?? theme.colors.primary,
    secondary: stored.secondary ?? theme.colors.secondary,
    page: stored.page ?? theme.colors.page,
  };
}

/** What a reset puts in the pickers: no colour of one's own, which shows as skali's. */
export function defaultColours(): Draft {
  return { hero: null, accent: null, primary: null, secondary: null, page: null };
}

/**
 * What a save of the draft changes. A colour is left out when it only shows what
 * is in force, so a theme follows skali's default until a colour is chosen.
 */
export function changedColours(stored: Theme, draft: Draft): ThemeChange {
  const shown = shownColours(stored);
  const change: ThemeChange = {};
  for (const part of Object.keys(shown) as Part[]) {
    const colour = draft[part];
    if (colour === null ? stored[part] !== null : colour !== shown[part]) {
      change[part] = colour;
    }
  }
  return change;
}

/** A colour not yet fully typed is left at its default in the sample. */
function previewed(draft: Draft, stored: Theme): Theme {
  const valid = (colour: string | null) =>
    colour !== null && /^#[0-9a-f]{6}$/i.test(colour) ? colour : null;
  return {
    hero: valid(draft.hero),
    accent: valid(draft.accent),
    primary: valid(draft.primary),
    secondary: valid(draft.secondary),
    page: valid(draft.page),
    logo: null,
    background: stored.background,
    background_image: stored.background_image,
    language: stored.language,
  };
}

/** The variables the sample is styled by: those of the colours being edited. */
export function sampleVars(draft: Draft, stored: Theme): Record<string, string> {
  return themeVars(previewed(draft, stored), theme.colors);
}

/** What picking a preset puts in the pickers. */
export function fromPreset(preset: (typeof presets)[number]): Draft {
  const { hero, accent, primary, secondary, page } = preset;
  return { hero, accent, primary, secondary, page };
}
