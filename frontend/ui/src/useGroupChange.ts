import { ApiError, type Group, type UserSummary } from "@skali/client";
import { useState } from "react";
import { missingFromMembership } from "./groupMembers";
import { groupRefusal } from "./groupRefusals";
import { groupsTexts } from "./texts/groups";
import { userGone } from "./userRefusals";

/** What a page has after reading anew. */
export interface Lists {
  /** Null if they could not be read. */
  users: UserSummary[] | null;
  groups: Group[];
}

/**
 * Makes changes; `onChanged` follows each one, refused or not, and gives the
 * lists if they could be read. `onGone` is told that what a change was about
 * no longer exists, to say so where it stays when the lists lose it, and null
 * when a new change begins.
 */
export function useGroupChange(
  onChanged: () => Promise<Lists | undefined>,
  onGone: (message: string | null) => void,
) {
  const [message, setMessage] = useState<string | null>(null);
  const [waiting, setWaiting] = useState(false);

  /**
   * False when the change was refused or failed. `failed` is shown if the
   * server gives no account of that. `membership` names whom a change of
   * members is about.
   */
  async function change(
    call: () => Promise<void>,
    failed: string,
    membership?: { userId: number; groupName: string },
  ): Promise<boolean> {
    setMessage(null);
    onGone(null);
    setWaiting(true);
    let refusal: string | null = null;
    let notFound = false;
    try {
      await call();
    } catch (error) {
      refusal = groupRefusal(error, failed);
      notFound = error instanceof ApiError && error.status === 404;
    }
    // The buttons wait for the list too, so that they never offer what was just done
    const lists = await onChanged();
    // Asked after a success too: taking a deleted user out of a group succeeds
    const missing =
      membership &&
      lists &&
      missingFromMembership(membership.userId, membership.groupName, lists.users, lists.groups);
    if (missing === "user") {
      onGone(userGone());
    } else if (missing === "group" || notFound) {
      onGone(groupsTexts.groupGone);
    } else {
      setMessage(refusal);
    }
    setWaiting(false);
    return refusal === null;
  }

  return { message, waiting, change };
}
