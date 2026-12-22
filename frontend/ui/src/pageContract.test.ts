import { describe, expect, it } from "vitest";
import { pageProblems } from "./pageContract";

const page = () => null;

describe("page contract", () => {
  it("names the tile and the route of a page that no route declares", () => {
    const problems = pageProblems(
      [{ id: "news", tiles: [{ id: "news", route: "/news" }] }],
      [{ moduleId: "news", pages: { "/news": page, "/news/old": page } }],
    );
    expect(problems).toEqual([
      "tile 'news' exports a page for '/news/old', a route its backend does not declare",
    ]);
  });

  it("names the tile and the route of a declared route that has no page", () => {
    const problems = pageProblems(
      [
        {
          id: "news",
          tiles: [
            { id: "news", route: "/news" },
            { id: "news-admin", route: "/news/admin" },
          ],
        },
      ],
      [{ moduleId: "news", pages: { "/news": page } }],
    );
    expect(problems).toEqual([
      "tile 'news' has no page for '/news/admin', a route its backend declares",
    ]);
  });

  it("skips a tile without a frontend folder", () => {
    const problems = pageProblems([{ id: "news", tiles: [{ id: "news", route: "/news" }] }], []);
    expect(problems).toEqual([]);
  });

  it("refuses a page route that two tiles declare", () => {
    const problems = pageProblems(
      [
        { id: "news", tiles: [{ id: "news", route: "/news" }] },
        { id: "blog", tiles: [{ id: "blog", route: "/news" }] },
      ],
      [],
    );
    expect(problems).toEqual(["tiles 'news' and 'blog' both declare the page route '/news'"]);
  });

  it.each(["/login", "/setup", "/account", "/admin", "/admin/users", "/admin/reports/2026"])(
    "refuses a tile that declares %s",
    (route) => {
      const problems = pageProblems([{ id: "news", tiles: [{ id: "news", route }] }], []);
      expect(problems).toEqual([
        `tile 'news' declares the page route '${route}', which is the shell's`,
      ]);
    },
  );

  it("allows a route that only starts with the letters of /admin", () => {
    expect(
      pageProblems([{ id: "news", tiles: [{ id: "news", route: "/administration" }] }], []),
    ).toEqual([]);
  });
});
