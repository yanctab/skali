import type { UserSummary } from "@skali/client";
import { describe, expect, it } from "vitest";
import { queryUsers } from "./userQuery";

function user(
  id: number,
  email: string,
  display_name: string,
  status: UserSummary["status"] = "active",
): UserSummary {
  return {
    id,
    email,
    display_name,
    status,
    is_admin: false,
    groups: [],
    scoped_roles: [],
    created_at: "2026-03-12T12:00:00Z",
    has_password: false,
    last_login_at: null,
  };
}

const ann = user(1, "ann@club.example", "Ann Berg");
const bo = user(2, "bo@club.example", "Bo Lind", "invited");
const cy = user(3, "cy@club.example", "Cy Dahl", "disabled");
const users = [ann, bo, cy];

describe("user query", () => {
  it("matches the search on email and name, whatever the case", () => {
    expect({
      email: queryUsers(users, { search: "BO@Club" }),
      name: queryUsers(users, { search: "dAHL" }),
    }).toEqual({ email: [bo], name: [cy] });
  });

  it("keeps only the users with the status of the filter", () => {
    expect(queryUsers(users, { search: "", status: "invited" })).toEqual([bo]);
  });

  it("sorts by the name shown, then email and id, however the users came", () => {
    const zoe = user(5, "a@club.example", "Zoe Ek");
    // Without a name the email is what is shown
    const bare = user(6, "bea@club.example", " ");
    // The server has unique emails; the id settles a tie all the same
    const twin = { ...ann, id: 4 };
    expect({
      one: queryUsers([zoe, cy, twin, bare, bo, ann], { search: "" }),
      other: queryUsers([ann, bo, bare, twin, cy, zoe], { search: "" }),
    }).toEqual({
      one: [ann, twin, bare, bo, cy, zoe],
      other: [ann, twin, bare, bo, cy, zoe],
    });
  });
});
