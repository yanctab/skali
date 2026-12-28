import type { Group, UserSummary } from "@skali/client";
import { compareNames } from "@skali/kit";
import { byName } from "./userQuery";

/** The groups in the order of their titles. */
export function byTitle(groups: Group[]): Group[] {
  return [...groups].sort((a, b) => compareNames(a.title, b.title) || compareNames(a.name, b.name));
}

/** The titles of the groups a user is in, in the order they are sorted by. */
export function groupTitles(names: string[], groups: Group[]): string[] {
  return byTitle(groups)
    .filter((group) => names.includes(group.name))
    .map((group) => group.title);
}

/** The group's members as people, by name. An id without a user is left out. */
export function groupMembers(group: Group, users: UserSummary[]): UserSummary[] {
  return users.filter((user) => group.members.includes(user.id)).sort(byName);
}

/** The users the group can still take, by name. */
export function nonMembers(group: Group, users: UserSummary[]): UserSummary[] {
  return users.filter((user) => !group.members.includes(user.id)).sort(byName);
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
