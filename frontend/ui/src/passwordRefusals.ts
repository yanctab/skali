// Why the server refused a password, in words.

import { ApiError } from "@skali/client";

/** Why a new password was refused, by the server's weakness. */
export const weaknesses: Record<string, string> = {
  too_short: "The password is too short. Use at least 10 characters.",
  common: "That password is too common. Choose another one.",
  contains_email: "The password contains your email address. Choose another one.",
};

/** Why a password change was refused. */
export function changeRefusal(error: unknown): string {
  const refused = error instanceof ApiError ? error : null;
  if (refused?.reason === "invalid_credentials") {
    return "The current password is wrong.";
  }
  return weaknesses[refused?.weakness ?? ""] ?? "Could not change the password. Try again.";
}
