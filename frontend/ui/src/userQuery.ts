import type { UserStatus, UserSummary } from "@skali/client";

export interface UserQuery {
  /** Part of an email or a name; empty matches everyone. */
  search: string;
  /** Left out for every status. */
  status?: UserStatus;
}

/** The users that match. */
export function queryUsers(users: UserSummary[], { search, status }: UserQuery): UserSummary[] {
  const wanted = search.trim().toLowerCase();
  return users.filter(
    (user) =>
      (status === undefined || user.status === status) &&
      [user.email, user.display_name].some((text) => text.toLowerCase().includes(wanted)),
  );
}
