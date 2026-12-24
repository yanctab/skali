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
    takeEditRequest(router.state.location, router.navigate, () => (editing = true));
    expect(editing).toBe(true);
  });

  it("leaves edit view off on a panel opened without it", async () => {
    const router = onUsers();
    await router.navigate("/");
    let editing = false;
    takeEditRequest(router.state.location, router.navigate, () => (editing = true));
    expect(editing).toBe(false);
  });

  it("turns edit view on once: not on a reload, nor after Back and Forward", async () => {
    const router = onUsers();
    await router.navigate("/", { state: editRequestState });
    let turnedOn = 0;
    const take = () =>
      takeEditRequest(router.state.location, router.navigate, () => (turnedOn += 1));
    await take();
    // A reload reads the history entry again
    await take();
    await router.navigate(-1);
    await router.navigate(1);
    await take();
    expect([turnedOn, router.state.location.state]).toEqual([1, null]);
  });
});
