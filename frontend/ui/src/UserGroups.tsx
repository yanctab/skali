import type { Group, UserSummary } from "@skali/client";
import { Button, FormField, Message } from "@skali/kit";
import type { FormEvent } from "react";
import { client } from "./client";
import { useGroupChange, type Lists } from "./useGroupChange";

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
  const own = groups.filter((group) => user.groups.includes(group.name));
  const others = groups.filter((group) => !user.groups.includes(group.name));

  async function add(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const element = event.currentTarget;
    const name = String(new FormData(element).get("group"));
    const added = await change(
      () => client.addMember(name, user.id),
      "Could not add the user. Try again.",
      { userId: user.id, groupName: name },
    );
    if (added) {
      element.reset();
    }
  }

  return (
    <details>
      <summary className="cursor-pointer font-semibold">Manage groups</summary>
      <div className="mt-3 flex flex-col gap-3">
        {own.length === 0 && <p>In no group.</p>}
        <ul aria-label={`Groups of ${user.email}`} className="flex flex-col gap-2">
          {own.map((group) => (
            <li key={group.name} className="flex flex-wrap items-center justify-between gap-2">
              <span className="min-w-0">{group.title}</span>
              <Button
                variant="outline"
                aria-label={`Remove ${user.email} from ${group.name}`}
                disabled={waiting}
                onClick={() =>
                  void change(
                    () => client.removeMember(group.name, user.id),
                    "Could not remove the user. Try again.",
                    { userId: user.id, groupName: group.name },
                  )
                }
              >
                Remove
              </Button>
            </li>
          ))}
        </ul>
        {others.length > 0 && (
          <form onSubmit={add} className="flex flex-col gap-2 sm:flex-row sm:items-end">
            <FormField label="Add to a group">
              <select
                name="group"
                required
                defaultValue=""
                className="min-w-0 rounded-md border border-text/30 bg-surface px-3 py-2"
              >
                <option value="">Choose a group</option>
                {others.map((group) => (
                  <option key={group.name} value={group.name}>
                    {group.title}
                  </option>
                ))}
              </select>
            </FormField>
            <Button type="submit" disabled={waiting}>
              Add
            </Button>
          </form>
        )}
        {message && <Message>{message}</Message>}
      </div>
    </details>
  );
}
