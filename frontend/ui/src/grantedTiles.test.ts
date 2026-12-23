import type { Grant } from "@skali/client";
import { expect, test } from "vitest";
import { grantedTiles } from "./grantedTiles";

const tile = (id: string, grants: Grant[]) => ({
  id,
  module: id,
  title: id,
  enabled: true,
  grants,
  section: null,
  position: null,
  visibility: "locked" as const,
  visibility_overridden: false,
  permission: null,
  rule: null,
});

test("the granted tiles of a group are the tiles whose grants name that group", () => {
  const minutes = tile("minutes", [{ group: "board" }]);
  const tiles = [
    minutes,
    tile("news", ["public", "logged_in"]),
    tile("kit", [{ group: "coaches" }]),
  ];
  const books = tile("books", ["logged_in", { group: "coaches" }, { group: "board" }]);

  expect(grantedTiles([...tiles, books], "board")).toEqual([minutes, books]);
});
