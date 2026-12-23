import type { Theme } from "@skali/client";

/**
 * Draws once the stored theme is known, so that the default look never shows
 * first. `null`, the defaults, when it cannot be loaded.
 */
export async function themeFirst(
  load: () => Promise<Theme>,
  draw: (stored: Theme | null) => void,
): Promise<void> {
  draw(await load().catch(() => null));
}
