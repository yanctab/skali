import type { TilePages } from "@skali/kit";
import { AdminPage } from "./AdminPage";
import { GreetingPage } from "./GreetingPage";

export const pages: TilePages = { "/hello": GreetingPage, "/hello/admin": AdminPage };
