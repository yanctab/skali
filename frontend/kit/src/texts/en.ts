const events = (count: number) => `${count} ${count === 1 ? "event" : "events"}`;

export const en = {
  cancel: "Cancel",
  close: "Close",
  copy: "Copy",
  copied: "Copied",
  allDay: "All day",
  today: "today",
  cancelled: "Cancelled",
  eventCount: events,
  search: "Search",
  noMatch: "No match",
  clearAll: "Clear all",
  andMore: (count: number) => `and ${count} more`,
  moreCount: (count: number) => `+${count} more`,
  addAt: (time: string, day: string) => `Add at ${time}, ${day}`,
  openEvent: (event: string, day: string) => `Open ${event}, ${day}`,
  showDay: (count: number, time: string, day: string) =>
    `${events(count)} at ${time}, ${day}: show the day`,
};
