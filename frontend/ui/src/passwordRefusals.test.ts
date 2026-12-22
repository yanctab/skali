import { ApiError } from "@skali/client";
import { expect, test } from "vitest";
import { changeRefusal } from "./passwordRefusals";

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
