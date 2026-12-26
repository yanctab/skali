import type { TilePages } from "@skali/kit";
import { AdminPage } from "./AdminPage";
import { CalendarPage } from "./CalendarPage";
import { WeekendPostPage } from "./post/WeekendPostPage";
import { SyncPage } from "./SyncPage";

export const pages: TilePages = {
  "/calendar": CalendarPage,
  "/calendar/admin": AdminPage,
  "/calendar/sync": SyncPage,
  "/calendar/weekend-post": WeekendPostPage,
};
