import { expect, test } from "vitest";
import { groupMembers } from "./groupMembers";

const user = (id: number, email: string) => ({
  id,
  email,
  display_name: email,
  is_admin: false,
  groups: [],
  scoped_roles: [],
  status: "active" as const,
  last_login_at: null,
});

test("members are joined to users by id, and ids with no matching user are left out", () => {
  const [ann, bo, cy] = [
    user(1, "ann@club.example"),
    user(2, "bo@club.example"),
    user(3, "cy@club.example"),
  ];
  const board = { name: "board", title: "Board", members: [3, 1, 99] };

  expect(groupMembers(board, [ann, bo, cy])).toEqual([ann, cy]);
});
