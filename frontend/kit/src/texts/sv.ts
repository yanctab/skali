import type { en } from "./en";

const events = (count: number) => `${count} ${count === 1 ? "aktivitet" : "aktiviteter"}`;

export const sv: typeof en = {
  cancel: "Avbryt",
  close: "Stäng",
  copy: "Kopiera",
  copied: "Kopierat",
  allDay: "Heldag",
  today: "i dag",
  cancelled: "Inställd",
  clash: "Krock",
  tight: "Snävt",
  sameCup: "Samma cup",
  noCoach: "Ingen ledare",
  draft: "Utkast",
  requested: "Begärd",
  inProgress: "Pågår",
  accepted: "Godkänd",
  declined: "Avböjd",
  toReview: "Att granska",
  movesTo: "flyttas till",
  eventCount: events,
  search: "Sök",
  noMatch: "Ingen träff",
  clearAll: "Rensa alla",
  remove: (name) => `Ta bort ${name}`,
  andMore: (count) => `och ${count} till`,
  moreCount: (count) => `+${count} fler`,
  addAt: (time, day) => `Lägg till kl. ${time}, ${day}`,
  openEvent: (event, day) => `Öppna ${event}, ${day}`,
  showDay: (count, time, day) => `${events(count)} kl. ${time}, ${day}: visa dagen`,
};
