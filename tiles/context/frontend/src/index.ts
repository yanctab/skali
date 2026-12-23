import type { TilePages } from "@skali/kit";
import { AdminPage } from "./AdminPage";
import { SearchPage } from "./SearchPage";

export const pages: TilePages = {
  "/context/admin": AdminPage,
  "/context/search": SearchPage,
};
