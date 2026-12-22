import type { Group, UserSummary } from "@skali/client";

/** The group's members as people, in the users' order. An id without a user is left out. */
export function groupMembers(group: Group, users: UserSummary[]): UserSummary[] {
  return users.filter((user) => group.members.includes(user.id));
}

/** The users the group can still take, in the users' order. */
export function nonMembers(group: Group, users: UserSummary[]): UserSummary[] {
  return users.filter((user) => !group.members.includes(user.id));
}

/**
 * Which of the user and the group of a membership change has been deleted, if
 * one has, by the lists read after it. The server's answer does not tell.
 */
export function missingFromMembership(
  userId: number,
  groupName: string,
  /** Null if they could not be read, which says nothing about the user. */
  users: UserSummary[] | null,
  groups: Group[],
): "user" | "group" | null {
  if (users && !users.some((user) => user.id === userId)) {
    return "user";
  }
  return groups.some((group) => group.name === groupName) ? null : "group";
}
