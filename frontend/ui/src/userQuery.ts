import type { UserStatus, UserSummary } from "@skali/client";
import { compareNames } from "@skali/kit";

export interface UserQuery {
  /** Part of an email or a name; empty matches everyone. */
  search: string;
  /** Left out for every status. */
  status?: UserStatus;
}

/** What tells a user apart in a sentence: the email, or the name of one without. */
export const who = (user: Pick<UserSummary, "email" | "display_name">) =>
  user.email ?? user.display_name;

/** What is shown as a user's name: the email where there is none. */
const shownName = (user: UserSummary) => user.display_name.trim() || (user.email ?? "");

/** The order of users: by the name shown, then email and id. */
export const byName = (a: UserSummary, b: UserSummary) =>
  compareNames(shownName(a), shownName(b)) ||
  compareNames(a.email ?? "", b.email ?? "") ||
  a.id - b.id;

/** The users that match, in the order of `byName`. */
export function queryUsers(users: UserSummary[], { search, status }: UserQuery): UserSummary[] {
  const wanted = search.trim().toLowerCase();
  const matching = users.filter(
    (user) =>
      (status === undefined || user.status === status) &&
      [user.email ?? "", user.display_name].some((text) => text.toLowerCase().includes(wanted)),
  );
  return matching.sort(byName);
}
