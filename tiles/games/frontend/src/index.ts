import type { TilePages } from "@skali/kit";
import { AdminPage } from "./AdminPage";
import { SyncPage } from "./SyncPage";

export const pages: TilePages = {
  "/games/admin": AdminPage,
  "/games/sync": SyncPage,
};
