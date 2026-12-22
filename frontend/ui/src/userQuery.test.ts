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

  it("sorts by email then id, however the users came", () => {
    // The server has unique emails; the id settles a tie all the same
    const twin = { ...ann, id: 4 };
    expect({
      one: queryUsers([cy, twin, bo, ann], { search: "" }),
      other: queryUsers([ann, bo, twin, cy], { search: "" }),
    }).toEqual({ one: [ann, twin, bo, cy], other: [ann, twin, bo, cy] });
  });
});
