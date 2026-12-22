// What a tile's frontend and the shell agree on.

import type { Client } from "@skali/client";
import type { ComponentType } from "react";

/** What the shell gives a page. */
export interface TilePageProps {
  /** Requests go to this module's routes. */
  moduleId: string;
  /** The tile whose route the page is; a module may have several tiles. */
  tileId: string;
  /** The parameters of the route, such as `id` of `/news/:id`. */
  params: Readonly<Record<string, string | undefined>>;
  /** The only way a page talks to the server. */
  client: Client;
}

/** A tile's pages, each under the route its backend declares. */
export type TilePages = Record<string, ComponentType<TilePageProps>>;
