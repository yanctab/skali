import type { TilePages } from "@skali/kit";
import { AdminPage } from "./AdminPage";
import { CalendarPage } from "./CalendarPage";
import { SyncPage } from "./SyncPage";

export const pages: TilePages = {
  "/calendar": CalendarPage,
  "/calendar/admin": AdminPage,
  "/calendar/sync": SyncPage,
};
