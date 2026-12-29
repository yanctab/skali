import type { UserSummary } from "@skali/client";
import { usersTexts } from "./texts/users";
import { who } from "./userQuery";

/** What is asked before a user is deleted: it names only what the user has. */
export function deleteQuestion(user: UserSummary): string {
  switch (user.status) {
    // No address and no logins (ADR 0037)
    case "registered":
      return usersTexts.deleteRegisteredQuestion(who(user));
    // An address, and no password to log in with yet
    case "invited":
      return usersTexts.deleteInvitedQuestion(who(user));
    default:
      return usersTexts.deleteQuestion(who(user));
  }
}
