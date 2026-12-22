import type { Group, UserSummary } from "@skali/client";

/** The group's members as people, in the users' order. An id without a user is left out. */
export function groupMembers(group: Group, users: UserSummary[]): UserSummary[] {
  return users.filter((user) => group.members.includes(user.id));
}
