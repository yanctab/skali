import type { TilePages } from "@skali/kit";
import { AdminPage } from "./AdminPage";
import { TeamsPage } from "./TeamsPage";

export const pages: TilePages = {
  "/teams": TeamsPage,
  "/teams/admin": AdminPage,
};
