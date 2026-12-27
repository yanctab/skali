import type { Theme } from "@skali/client";
import { knownLanguage, setLanguage } from "@skali/kit/language";

/**
 * Loads the app only once the stored theme and the language are on the page, so
 * that neither the default look nor another language ever shows first. When
 * they cannot be loaded, the theme is `null`, the defaults, and the language
 * the one the start page states.
 */
export async function themeFirst(
  root: { lang: string },
  load: () => Promise<Theme>,
  apply: (stored: Theme | null) => void,
  loadApp: () => Promise<{ draw: () => void }>,
): Promise<void> {
  const stored = await load().catch(() => null);
  const language = knownLanguage(stored?.language ?? root.lang);
  root.lang = language;
  setLanguage(language);
  apply(stored);
  (await loadApp()).draw();
}
