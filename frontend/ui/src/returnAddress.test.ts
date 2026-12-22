import { expect, test } from "vitest";
import { returnAddress } from "./returnAddress";

test("login returns to the address inside skali that it was given", () => {
  expect(returnAddress("/hello/admin?tab=1#top")).toBe("/hello/admin?tab=1#top");
});

test.each([
  null,
  "",
  "hello",
  "https://elsewhere.example/",
  "//elsewhere.example",
  "/\\elsewhere.example",
  "/\t/elsewhere.example",
  "/.//elsewhere.example",
  "javascript:alert(1)",
])("an address that may lead outside skali, %j, gives the panel", (next) => {
  expect(returnAddress(next)).toBe("/");
});
