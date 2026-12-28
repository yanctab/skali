import { ApiError } from "@skali/client";
import { setLanguage } from "@skali/kit/language";
import { expect, test } from "vitest";
import { changeRefusal, deadLink, loginRefusal, setRefusal } from "./passwordRefusals";

test.each([
  [new ApiError(403, "invalid_credentials"), "The current password is wrong."],
  [
    new ApiError(422, "weak_password", "too_short"),
    "The password is too short. Use at least 10 characters.",
  ],
  [new Error("the server answered 500"), "Could not change the password. Try again."],
])("a refused password change is told in words: %s", (error, words) => {
  expect(changeRefusal(error)).toBe(words);
});

const refused = (reason: string, weakness?: string) => new ApiError(422, reason, weakness);

test.each([
  ["wrong login", () => loginRefusal(refused("invalid_credentials"))],
  ["too many attempts", () => loginRefusal(refused("too_many_attempts"))],
  ["failed login", () => loginRefusal(new Error("500"))],
  ["expired link", () => deadLink("expired")],
  ["used link", () => deadLink("used")],
  ["unknown link", () => deadLink("unknown")],
  ["too short", () => setRefusal(refused("weak_password", "too_short"))],
  ["too common", () => setRefusal(refused("weak_password", "common"))],
  ["holds the address", () => setRefusal(refused("weak_password", "contains_email"))],
  ["failed to set", () => setRefusal(new Error("500"))],
  ["wrong current password", () => changeRefusal(refused("invalid_credentials"))],
  ["failed to change", () => changeRefusal(new Error("500"))],
])("a refusal is told in the chosen language: %s", (_name, words) => {
  try {
    const english = words();
    setLanguage("sv");
    expect(words()).not.toBe(english);
  } finally {
    setLanguage("en");
  }
});
