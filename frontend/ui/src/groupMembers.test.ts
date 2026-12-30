import { expect, test } from "vitest";
import {
  byTitle,
  groupMembers,
  groupTitles,
  missingFromMembership,
  nonMembers,
} from "./groupMembers";

const user = (id: number, email: string) => ({
  id,
  email,
  display_name: email,
  is_admin: false,
  groups: [],
  scoped_roles: [],
  status: "active" as const,
  created_at: "2026-03-12T12:00:00Z",
  has_password: false,
  last_login_at: null,
});

test("members are joined to users by id, and ids with no matching user are left out", () => {
  const [ann, bo, cy] = [
    user(1, "ann@club.example"),
    user(2, "bo@club.example"),
    user(3, "cy@club.example"),
  ];
  const board = { name: "board", title: "Board", members: [3, 1, 99], tiles: [] };

  expect(groupMembers(board, [ann, bo, cy])).toEqual([ann, cy]);
});

test("a membership change tells which of the user and the group has been deleted", () => {
  const ann = user(1, "ann@club.example");
  const board = { name: "board", title: "Board", members: [], tiles: [] };

  expect(missingFromMembership(1, "board", [ann], [board])).toBeNull();
  expect(missingFromMembership(2, "board", [ann], [board])).toBe("user");
  expect(missingFromMembership(1, "coaches", [ann], [board])).toBe("group");
});

test("a membership change calls no user deleted when the users could not be read", () => {
  const board = { name: "board", title: "Board", members: [], tiles: [] };

  expect(missingFromMembership(1, "board", null, [board])).toBeNull();
  expect(missingFromMembership(1, "coaches", null, [board])).toBe("group");
});

test("members and those who can be added are in the order of the names shown", () => {
  const users = [
    user(1, "cy@club.example"),
    user(2, "bo@club.example"),
    user(3, "di@club.example"),
  ];
  const ann = user(4, "ann@club.example");
  const board = { name: "board", title: "Board", members: [1, 2], tiles: [] };

  expect([groupMembers(board, [...users, ann]), nonMembers(board, [...users, ann])]).toEqual([
    [users[1], users[0]],
    [ann, users[2]],
  ]);
});

test("groups are in the order of their titles, not of their names", () => {
  const group = (name: string, title: string) => ({ name, title, members: [], tiles: [] });
  const [youth, board] = [group("a-youth", "Youth"), group("z-board", "Board")];

  expect(byTitle([youth, board])).toEqual([board, youth]);
});

test("a user's groups are named by the titles they are sorted by", () => {
  const groups = [
    { name: "zeta", title: "Zeta", members: [], tiles: [] },
    { name: "board", title: "Alpha board", members: [], tiles: [] },
    { name: "other", title: "Other", members: [], tiles: [] },
  ];
  expect(groupTitles(["zeta", "board"], groups)).toEqual(["Alpha board", "Zeta"]);
});
