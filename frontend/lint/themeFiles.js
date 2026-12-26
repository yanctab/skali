// Which files the rules about a page's look are for (ADR 0019).
export const CHECKED = /\/(tiles\/[^/]+\/frontend|frontend\/ui)\//;
// The files that define the theme, its defaults, presets and derivation, and
// their tests: the values are written there
export const THEME_FILES =
  /\/frontend\/ui\/src\/((theme|themeVars)(\.test)?|(themeDraft|themeFirst)\.test)\.ts$/;
