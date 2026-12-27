// Dates, numbers and names in the chosen language (ADR 0032). Everything that
// is written or compared by the rules of a language goes through here, and
// `just lint` refuses `Intl` and its relatives anywhere else.

import { languageInForce } from "./language";

/** Where a language has rules of its own to choose between: English is British. */
const locales: Record<string, string> = { en: "en-GB", sv: "sv-SE" };

function locale(): string {
  const language = languageInForce();
  if (!language) throw new Error("something was written or sorted before the language was set");
  return locales[language] ?? language;
}

/**
 * A way of writing a date or a time, as `Intl.DateTimeFormat` with the same
 * options, in the language that is chosen when it writes: it may be kept in a
 * constant. A timezone that is not known is refused at once.
 */
export function dateFormat(options: Intl.DateTimeFormatOptions) {
  // Made to be refused here rather than where the first date is written
  new Intl.DateTimeFormat("en-GB", options);
  const inLanguage = () => new Intl.DateTimeFormat(locale(), options);
  return {
    format: (time: Date) => inLanguage().format(time),
    formatToParts: (time: Date) => inLanguage().formatToParts(time),
  };
}

/** The day of a time in a timezone, as `2027-08-16`, whatever the language is. */
export function isoDay(time: Date, timeZone?: string): string {
  // The Swedish way of writing a date is the ISO one
  return new Intl.DateTimeFormat("sv-SE", { timeZone }).format(time);
}

export function formatNumber(value: number): string {
  return new Intl.NumberFormat(locale()).format(value);
}

/** Which of two names comes first; a number in them counts as one, so 2 comes before 10. */
export function compareNames(one: string, other: string): number {
  return one.localeCompare(other, locale(), { numeric: true });
}

/** With a capital first, such as for a day as a heading: Swedish writes days in lower case. */
export function capitalised(text: string): string {
  return text.charAt(0).toUpperCase() + text.slice(1);
}
