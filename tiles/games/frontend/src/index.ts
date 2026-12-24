import type { TilePages } from "@skali/kit";
import { AdminPage } from "./AdminPage";
import { GamesPage } from "./GamesPage";
import { WeekendPostPage } from "./post/WeekendPostPage";
import { SyncPage } from "./SyncPage";

export const pages: TilePages = {
  "/games": GamesPage,
  "/games/admin": AdminPage,
  "/games/sync": SyncPage,
  "/games/weekend-post": WeekendPostPage,
};
