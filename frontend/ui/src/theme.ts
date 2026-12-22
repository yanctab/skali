// Name, logo, colours and fonts of the frontend, with skali's defaults (ADR 0010
// section 5). Pages take them from here and never write their own.
// The fonts are built into the frontend: nothing is fetched from another host.
import "@fontsource-variable/figtree";
import "@fontsource/schibsted-grotesk/800.css";
import logo from "./logo.svg";

export const theme = {
  name: "skali",
  logo,
  colors: {
    primary: "#1f5f8b",
    onPrimary: "#ffffff",
    background: "#f6f7f9",
    text: "#1c2430",
    surface: "#ffffff",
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
  },
};

/** Puts the theme on the document, where the styles read it. */
export function applyTheme(root: HTMLElement) {
  document.title = theme.name;
  document.querySelector<HTMLLinkElement>("link[rel=icon]")!.href = theme.logo;
  root.style.setProperty("--theme-primary", theme.colors.primary);
  root.style.setProperty("--theme-on-primary", theme.colors.onPrimary);
  root.style.setProperty("--theme-background", theme.colors.background);
  root.style.setProperty("--theme-text", theme.colors.text);
  root.style.setProperty("--theme-surface", theme.colors.surface);
  root.style.setProperty("--theme-danger", theme.colors.danger);
  root.style.setProperty("--theme-hero", theme.colors.hero);
  root.style.setProperty("--theme-on-hero", theme.colors.onHero);
  root.style.setProperty("--theme-accent", theme.colors.accent);
  root.style.setProperty("--theme-on-accent", theme.colors.onAccent);
  root.style.setProperty("--theme-font-display", theme.fonts.display);
  root.style.setProperty("--theme-font-body", theme.fonts.body);
}
