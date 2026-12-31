import type { Group, UserSummary } from "@skali/client";
import {
  Badge,
  Button,
  FormField,
  Message,
  Select,
  Summary,
  focusWhenGone,
  rowsBeside,
} from "@skali/kit";
import type { FormEvent } from "react";
import { client } from "./client";
import { byTitle } from "./groupMembers";
import { usersTexts } from "./texts/users";
import { useGroupChange, type Lists } from "./useGroupChange";
import { who } from "./userQuery";

interface UserGroupsProps {
  user: UserSummary;
  /** Every group, to title the user's own and to choose new ones from. */
  groups: Group[];
  onChanged: () => Promise<Lists | undefined>;
  onGone: (message: string | null) => void;
}

/** The groups one account is in, with adding and removing. */
export function UserGroups({ user, groups, onChanged, onGone }: UserGroupsProps) {
  const { message, waiting, change } = useGroupChange(onChanged, onGone);
  const sorted = byTitle(groups);
  const own = sorted.filter((group) => user.groups.includes(group.name));
  const others = sorted.filter((group) => !user.groups.includes(group.name));

  async function add(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const element = event.currentTarget;
    const name = String(new FormData(element).get("group"));
    // The form goes with the last group to add
    const section = element.closest("details");
    focusWhenGone(element, () => [section?.querySelector("summary")]);
    const added = await change(() => client.addMember(name, user.id), usersTexts.addFailed, {
      userId: user.id,
      groupName: name,
    });
    if (added) {
      element.reset();
    }
  }

  return (
    <details>
      <Summary>{usersTexts.manageGroups}</Summary>
      <div className="mt-3 flex flex-col gap-3">
        {own.length === 0 && <p className="text-muted">{usersTexts.inNoGroup}</p>}
        <ul aria-label={usersTexts.groupsOf(who(user))} className="flex flex-col gap-2">
          {own.map((group) => (
            <li
              key={group.name}
              tabIndex={-1}
              className="flex flex-wrap items-center justify-between gap-2"
            >
              <span className="min-w-0">
                <Badge>{group.title}</Badge>
              </span>
              <Button
                variant="quiet"
                size="sm"
                aria-label={usersTexts.removeFromGroup(who(user), group.name)}
                aria-disabled={waiting}
                onClick={(event) => {
                  const from = event.currentTarget;
                  const beside = rowsBeside(from);
                  const section = from.closest("details");
                  focusWhenGone(from, () => [...beside, section?.querySelector("summary")]);
                  void change(
                    () => client.removeMember(group.name, user.id),
                    usersTexts.removeFailed,
                    { userId: user.id, groupName: group.name },
                  );
                }}
              >
                {usersTexts.remove}
              </Button>
            </li>
          ))}
        </ul>
        {others.length > 0 && (
          <form onSubmit={add} className="flex flex-col gap-2 sm:flex-row sm:items-end">
            <FormField label={usersTexts.addToGroup}>
              <Select name="group" required defaultValue="">
                <option value="">{usersTexts.chooseGroup}</option>
                {others.map((group) => (
                  <option key={group.name} value={group.name}>
                    {group.title}
                  </option>
                ))}
              </Select>
            </FormField>
            <Button type="submit" aria-disabled={waiting}>
              {usersTexts.add}
            </Button>
          </form>
        )}
        {message && <Message>{message}</Message>}
      </div>
    </details>
  );
}
