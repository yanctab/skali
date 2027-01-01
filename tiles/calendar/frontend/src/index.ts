import type { TilePages } from "@skali/kit";
import { AdminPage } from "./AdminPage";
import { CalendarPage, GameSchedulePage } from "./CalendarPage";
import { WeekendPostPage } from "./post/WeekendPostPage";
import { WeekendPostSettingsPage } from "./post/WeekendPostSettingsPage";
import { SyncPage } from "./SyncPage";

export const pages: TilePages = {
  "/calendar": CalendarPage,
  "/calendar/admin": AdminPage,
  "/calendar/games": GameSchedulePage,
  "/calendar/sync": SyncPage,
  "/calendar/weekend-post": WeekendPostPage,
  "/calendar/weekend-post-admin": WeekendPostSettingsPage,
};
