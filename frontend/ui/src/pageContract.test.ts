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
});
