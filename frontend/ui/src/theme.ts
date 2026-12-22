// Name, logo and colours of the frontend, with skali's defaults (ADR 0010
// section 5). Pages take them from here and never write their own.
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
}
