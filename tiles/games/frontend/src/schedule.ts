export const day = (time: string) => time.slice(0, 10);
export const clock = (time: string) => time.slice(11, 16);

/** Today where the reader is, as `2027-08-16`. */
function today(): string {
  // The Swedish way of writing a date is the ISO one
  return new Date().toLocaleDateString("sv-SE");
}

/** A date in words, such as `1 July 2027`. */
export function longDate(date: string): string {
  return new Intl.DateTimeFormat("en-GB", {
    day: "numeric",
    month: "long",
    year: "numeric",
    timeZone: "UTC",
  }).format(new Date(`${date}T00:00:00Z`));
}

/** A date briefly, such as `16 Aug`, with the year when it is not this one. */
export function shortDate(date: string): string {
  return new Intl.DateTimeFormat("en-GB", {
    day: "numeric",
    month: "short",
    year: date.slice(0, 4) === today().slice(0, 4) ? undefined : "numeric",
    timeZone: "UTC",
  }).format(new Date(`${date}T00:00:00Z`));
}
