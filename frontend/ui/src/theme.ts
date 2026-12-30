// Name, logo, colours and fonts of the frontend, with skali's defaults (ADR 0010
// section 5). Pages take them from here and never write their own.
// The fonts are built into the frontend: nothing is fetched from another host.
import "@fontsource-variable/figtree";
import "@fontsource/dancing-script/latin-400.css";
import "@fontsource/schibsted-grotesk/800.css";
import "@fontsource/unbounded/latin-700.css";
import type { Theme } from "@skali/client";
import { useSyncExternalStore } from "react";
import logo from "./logo.svg";
import { themeVars } from "./themeVars";

export const theme = {
  name: "skali",
  logo,
  colors: {
    primary: "#1f5f8b",
    onPrimary: "#ffffff",
    /** A second highlight, for variation. */
    secondary: "#1d7a74",
    onSecondary: "#ffffff",
    /** The light background of admin and form pages. */
    page: "#f6f7f9",
    text: "#1c2430",
    danger: "#b3261e",
    /** The dark surface, such as the menu bar. */
    hero: "#10344e",
    onHero: "#ffffff",
    /** What stands out on the dark surface; too weak on light ones. */
    accent: "#ff9f6e",
    onAccent: "#1d130d",
  },
  fonts: {
    /** Headings and the name in the menu bar. */
    display: '"Schibsted Grotesk", system-ui, sans-serif',
    body: '"Figtree Variable", system-ui, sans-serif',
    /** The word before skáli's name in the footer, as if written by hand. */
    hand: '"Dancing Script", system-ui, sans-serif',
    /** skáli's own name in the footer. */
    wordmark: '"Unbounded", system-ui, sans-serif',
  },
};

// The logo on the document: the admin's own, or else the default
let shownLogo = logo;
const logoWatchers = new Set<() => void>();

function watchLogo(changed: () => void) {
  logoWatchers.add(changed);
  return () => logoWatchers.delete(changed);
}

/** The logo to show, which follows what `applyTheme` was last given. */
export function useLogo(): string {
  const shown = () => shownLogo;
  return useSyncExternalStore(watchLogo, shown, shown);
}

/** Puts the theme on the document, where the styles read it. */
export function applyTheme(root: HTMLElement, stored: Theme | null = null) {
  shownLogo = stored?.logo ?? theme.logo;
  document.querySelector<HTMLLinkElement>("link[rel=icon]")!.href = shownLogo;
  logoWatchers.forEach((changed) => changed());
  root.style.setProperty("--theme-text", theme.colors.text);
  root.style.setProperty("--theme-danger", theme.colors.danger);
  for (const [name, value] of Object.entries(themeVars(stored, theme.colors))) {
    root.style.setProperty(name, value);
  }
  root.style.setProperty("--theme-font-display", theme.fonts.display);
  root.style.setProperty("--theme-font-body", theme.fonts.body);
  root.style.setProperty("--theme-font-hand", theme.fonts.hand);
  root.style.setProperty("--theme-font-wordmark", theme.fonts.wordmark);
}
