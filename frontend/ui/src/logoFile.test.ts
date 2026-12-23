import { expect, test } from "vitest";
import { logoProblem } from "./logoFile";

test("a file the server would refuse is named before it is sent", () => {
  const problem = (type: string, size: number) => logoProblem({ type, size });

  expect([
    problem("image/png", 1024 * 1024),
    problem("image/webp", 1),
    problem("image/jpeg", 1),
    problem("image/svg+xml", 1),
    problem("image/png", 1024 * 1024 + 1),
  ]).toEqual([null, null, null, "unsupported_image", "image_too_large"]);
});
