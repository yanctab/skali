// Why the server refused a login or a password, in words.

import { ApiError } from "@skali/client";
import { loginTexts } from "./texts/login";

/** Why a login was refused. */
export function loginRefusal(error: unknown): string {
  const reason = error instanceof ApiError ? error.reason : null;
  if (reason === "invalid_credentials") return loginTexts.wrongLogin;
  if (reason === "too_many_attempts") return loginTexts.tooManyAttempts;
  return loginTexts.loginFailed;
}

/** Why a link no longer works, by the server's reason; none when it still does. */
export function deadLink(reason: string): string | undefined {
  if (reason === "expired") return loginTexts.linkExpired;
  if (reason === "used") return loginTexts.linkUsed;
  if (reason === "unknown") return loginTexts.linkUnknown;
}

/** Why a new password was refused, by the server's weakness; none for another refusal. */
function weakness(error: ApiError | null): string | undefined {
  if (error?.weakness === "too_short") return loginTexts.passwordTooShort;
  if (error?.weakness === "common") return loginTexts.passwordCommon;
  if (error?.weakness === "contains_email") return loginTexts.passwordHasEmail;
}

/** Why a password could not be set from a link. */
export function setRefusal(error: unknown): string {
  return weakness(error instanceof ApiError ? error : null) ?? loginTexts.setFailed;
}

/** Why a password change was refused. */
export function changeRefusal(error: unknown): string {
  const refused = error instanceof ApiError ? error : null;
  if (refused?.reason === "invalid_credentials") return loginTexts.wrongCurrentPassword;
  return weakness(refused) ?? loginTexts.changeFailed;
}
