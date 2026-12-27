// The language of the interface and the texts in it (ADR 0032). What starts a
// page loads this as `@skali/kit/language`, without the rest of the kit, so
// that the language is set before anything asks for a text.

/**
 * The languages skali ships, each by its own name, which is the same whatever the
 * interface is in. The server knows the same.
 */
export const languageNames: Readonly<Record<string, string>> = { en: "English", sv: "Svenska" };

const languages = Object.keys(languageNames);

let chosen: string | undefined;

/** A language as the server or the start page states it: English when unknown. */
export const knownLanguage = (code: string) => (languages.includes(code) ? code : "en");

/** Chooses the language of every text, before the first one is asked for. */
export function setLanguage(code: string): void {
  chosen = code;
}

/** The chosen language; none when a page asks before one is chosen. */
export function languageInForce(): string | undefined {
  if (chosen) return chosen;
  // Outside a browser, as in a unit test, nothing chooses one
  return typeof document === "undefined" ? "en" : undefined;
}

/** What a text file holds: a text, or a function for one with something in it. */
type Texts = Record<string, string | ((...args: never[]) => string)>;

/**
 * The texts of one module, from its file for each language: `texts.cancel`
 * is that text in the chosen language. English and Swedish are complete; a
 * further language may lack texts, and English is given for those. Read a
 * text where it is shown: one kept in a constant is asked for too early.
 */
export function texts<T extends Texts>(files: {
  en: T;
  sv: NoInfer<T>;
  [further: string]: NoInfer<Partial<T>>;
}): Readonly<T> {
  const joined = {} as T;
  for (const name of Object.keys(files.en) as (keyof T & string)[]) {
    Object.defineProperty(joined, name, {
      enumerable: true,
      get: () => {
        const language = languageInForce();
        if (!language) {
          throw new Error(`the text "${name}" was asked for before the language was set`);
        }
        return files[language]?.[name] ?? files.en[name];
      },
    });
  }
  return joined;
}

/**
 * The texts of a module that has one language only, shown whatever the setting
 * is. For a variant's own tiles; skali's have every language, through `texts`.
 */
export function oneLanguageTexts<T extends Texts>(file: T): Readonly<T> {
  return file;
}
