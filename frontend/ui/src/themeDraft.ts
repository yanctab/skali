// The colours of the Theme page's pickers, while they are being edited. Pure,
// so that it is tested without a page.

import type { Theme, ThemeChange } from "@skali/client";
import { theme } from "./theme";
import { presets, themeVars } from "./themeVars";

export type Part = Exclude<keyof ThemeChange, "background">;
export type Draft = Record<Part, string>;

/** The colours as the panel has them: the stored ones, or else the defaults. */
export function shownColours(stored: Theme): Draft {
  return {
    hero: stored.hero ?? theme.colors.hero,
    accent: stored.accent ?? theme.colors.accent,
    primary: stored.primary ?? theme.colors.primary,
    secondary: stored.secondary ?? theme.colors.secondary,
    page: stored.page ?? theme.colors.page,
  };
}

/** A colour not yet fully typed is left at its default in the sample. */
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
