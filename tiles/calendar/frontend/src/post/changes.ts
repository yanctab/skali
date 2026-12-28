/**
 * The fields of `now` that differ from `stored`. A form sends only these: a
 * default the server showed, saved as it was, would then stay in that language.
 */
export function changes<T extends object>(stored: T, now: T): Partial<T> {
  const keys = Object.keys(now) as (keyof T)[];
  return Object.fromEntries(
    keys.filter((key) => now[key] !== stored[key]).map((key) => [key, now[key]]),
  ) as Partial<T>;
}
