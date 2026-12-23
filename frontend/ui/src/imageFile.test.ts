import { expect, test } from "vitest";
import { imageProblem } from "./imageFile";

test("a file the server would refuse is named before it is sent", () => {
  const problem = (type: string, size: number) => imageProblem("logo", { type, size });

  expect([
    problem("image/png", 1024 * 1024),
    problem("image/webp", 1),
    problem("image/jpeg", 1),
    problem("image/svg+xml", 1),
    problem("image/png", 1024 * 1024 + 1),
  ]).toEqual([null, null, null, "unsupported_image", "image_too_large"]);
});

test("a background may weigh 2 MB", () => {
  const problem = (size: number) => imageProblem("background", { type: "image/png", size });

  expect([problem(2 * 1024 * 1024), problem(2 * 1024 * 1024 + 1)]).toEqual([
    null,
    "image_too_large",
  ]);
});
