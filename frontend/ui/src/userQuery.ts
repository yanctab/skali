import type { UserSummary } from "@skali/client";

export interface UserQuery {
  /** Part of an email or a name; empty matches everyone. */
  search: string;
}

/** The users that match. */
export function queryUsers(users: UserSummary[], { search }: UserQuery): UserSummary[] {
  const wanted = search.trim().toLowerCase();
  return users.filter(({ email, display_name }) =>
    [email, display_name].some((text) => text.toLowerCase().includes(wanted)),
  );
}
