import { createMemoryRouter } from "react-router";
import { describe, expect, it } from "vitest";
import { editRequestState, takeEditRequest } from "./editRequest";

/** A browser's history, on an admin page. */
function onUsers() {
  return createMemoryRouter([{ path: "*", element: null }], {
    initialEntries: ["/admin/users"],
  });
}

describe("the one-time request for edit view", () => {
  it("turns edit view on when the panel is opened with it", async () => {
    const router = onUsers();
    await router.navigate("/", { state: editRequestState });
    let editing = false;
    takeEditRequest(router.state.location, () => (editing = true));
    expect(editing).toBe(true);
  });

  it("leaves edit view off on a panel opened without it", async () => {
    const router = onUsers();
    await router.navigate("/");
    let editing = false;
    takeEditRequest(router.state.location, () => (editing = true));
    expect(editing).toBe(false);
  });
});
