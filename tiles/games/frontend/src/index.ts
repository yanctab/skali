import type { TilePages } from "@skali/kit";
import { AdminPage } from "./AdminPage";
import { GamesPage } from "./GamesPage";

export const pages: TilePages = { "/games": GamesPage, "/games/admin": AdminPage };
