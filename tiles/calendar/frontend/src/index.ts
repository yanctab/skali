import type { TilePages } from "@skali/kit";
import { AdminPage } from "./AdminPage";
import { SyncPage } from "./SyncPage";

export const pages: TilePages = {
  "/calendar/admin": AdminPage,
  "/calendar/sync": SyncPage,
};
