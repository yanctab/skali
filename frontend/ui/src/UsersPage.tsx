import type { Group, UserStatus, UserSummary } from "@skali/client";
import { Button, ConfirmDialog, FormField, Message, PageLayout, TextInput } from "@skali/kit";
import { useEffect, useState } from "react";
import { client } from "./client";
import { InviteForm } from "./InviteForm";
import { useSession } from "./session";
import { SetupLink } from "./SetupLink";
import { UserGroups } from "./UserGroups";
import { queryUsers } from "./userQuery";
import { userRefusal } from "./userRefusals";

const statuses: Record<UserStatus, string> = {
  invited: "Invited",
  active: "Active",
  disabled: "Disabled",
};

interface Change {
  call: () => Promise<void>;
  /** Shown if the server gives no account of a failure. */
  failed: string;
  /** Asked first, when the change is not to be made by one click. */
  confirm?: { question: string; label: string };
}

/** What can be done with one account; `onChanged` follows each change, refused or not. */
function UserActions({ user, onChanged }: { user: UserSummary; onChanged: () => Promise<void> }) {
  const { user: me } = useSession();
  const [link, setLink] = useState<string>();
  const [asking, setAsking] = useState<Change>();
  const [message, setMessage] = useState<string | null>(null);
  const [waiting, setWaiting] = useState(false);

  async function attempt(call: () => Promise<void>, failed: string) {
    setMessage(null);
    setWaiting(true);
    try {
      await call();
    } catch (error) {
      setMessage(userRefusal(error, failed));
    } finally {
      setWaiting(false);
    }
  }

  const makeLink = () =>
    attempt(
      async () => setLink((await client.passwordLink(user.id)).link),
      "Could not make a password link. Try again.",
    );

  // The buttons wait for the list too, so that they never offer what was just done
  const make = ({ call, failed }: Change) => attempt(() => call().finally(onChanged), failed);

  const action = (label: string, change: Change) => (
    <Button
      variant="outline"
      disabled={waiting}
      onClick={() => (change.confirm ? setAsking(change) : void make(change))}
    >
      {label}
    </Button>
  );

  return (
    <div className="mt-3 flex flex-col gap-3">
      <div role="group" aria-label={`Actions for ${user.email}`} className="flex flex-wrap gap-2">
        <Button variant="outline" disabled={waiting} onClick={() => void makeLink()}>
          Password link
        </Button>
        {user.status === "disabled"
          ? action("Re-enable", {
              call: () => client.enableUser(user.id),
              failed: "Could not re-enable the user. Try again.",
            })
          : action("Disable", {
              call: () => client.disableUser(user.id),
              failed: "Could not disable the user. Try again.",
              confirm: {
                question: `Disable ${user.email}? They are logged out and can no longer log in.`,
                label: "Disable",
              },
            })}
        {/* Only an active account can have a session */}
        {user.status === "active" &&
          action("Log out everywhere", {
            call: () => client.logoutEverywhere(user.id),
            failed: "Could not log the user out. Try again.",
            confirm: {
              question: `Log ${user.email} out everywhere? Every session of theirs ends.`,
              label: "Log out",
            },
          })}
        {user.is_admin
          ? action("Unmake admin", {
              call: () => client.unmakeAdmin(user.id),
              failed: "Could not take the admin flag from the user. Try again.",
              // With one's own flag, the admin pages go
              ...(user.id === me?.id && {
                confirm: {
                  question: "Remove your own admin flag? You will lose the admin pages.",
                  label: "Remove my admin flag",
                },
              }),
            })
          : action("Make admin", {
              call: () => client.makeAdmin(user.id),
              failed: "Could not make the user an admin. Try again.",
              confirm: {
                question: `Make ${user.email} an admin? Admins can manage all users and settings.`,
                label: "Make admin",
              },
            })}
      </div>
      {message && <Message>{message}</Message>}
      {link && <SetupLink email={user.email} link={link} />}
      {asking?.confirm && (
        <ConfirmDialog
          confirmLabel={asking.confirm.label}
          onCancel={() => setAsking(undefined)}
          onConfirm={() => {
            setAsking(undefined);
            void make(asking);
          }}
        >
          {asking.confirm.question}
        </ConfirmDialog>
      )}
    </div>
  );
}

interface UserItemProps {
  user: UserSummary;
  groups: Group[];
  onChanged: () => Promise<void>;
}

function UserItem({ user, groups, onChanged }: UserItemProps) {
  const facts = [
    ["Status", statuses[user.status]],
    ["Admin", user.is_admin ? "Yes" : "No"],
    ["Groups", user.groups.join(", ") || "None"],
    [
      "Last login",
      user.last_login_at === null ? "Never" : new Date(user.last_login_at).toLocaleString(),
    ],
  ];
  return (
    <li className="rounded-lg border border-text/15 bg-surface p-4 break-words">
      <p className="font-semibold">{user.display_name}</p>
      <p>{user.email}</p>
      {/* One under the other on a phone, beside each other where there is room */}
      <dl className="mt-2 grid gap-x-4 gap-y-1 text-sm sm:grid-cols-4">
        {facts.map(([name, value]) => (
          <div key={name} className="flex gap-2 sm:flex-col sm:gap-0">
            <dt className="text-text/70">{name}</dt>
            <dd>{value}</dd>
          </div>
        ))}
      </dl>
      <UserActions user={user} onChanged={onChanged} />
      <div className="mt-3">
        <UserGroups user={user} groups={groups} onChanged={onChanged} />
      </div>
    </li>
  );
}

export function UsersPage() {
  const { refresh } = useSession();
  // Null until the server has answered. Kept together: the groups a user can be
  // added to are told from both
  const [answer, setAnswer] = useState<{ users: UserSummary[]; groups: Group[] } | null>(null);
  const [failed, setFailed] = useState(false);
  const [search, setSearch] = useState("");
  const [status, setStatus] = useState<UserStatus>();

  async function load() {
    try {
      const [users, groups] = await Promise.all([client.listUsers(), client.listGroups()]);
      setAnswer({ users, groups });
      setFailed(false);
    } catch {
      setFailed(true);
    }
  }

  useEffect(() => {
    void load();
  }, []);

  // A change can be to the admin's own account, so who is logged in is asked too
  async function reload() {
    await Promise.all([load(), refresh()]);
  }

  const shown = answer && queryUsers(answer.users, { search, status });

  return (
    <PageLayout title="Users">
      <InviteForm onInvited={() => void load()} />
      <div className="mb-4 flex flex-col gap-3 sm:flex-row sm:items-end">
        <FormField label="Search by email or name">
          <TextInput type="search" value={search} onChange={(e) => setSearch(e.target.value)} />
        </FormField>
        <FormField label="Status">
          <select
            value={status ?? ""}
            onChange={(e) => setStatus((e.target.value || undefined) as UserStatus | undefined)}
            className="rounded-md border border-text/30 bg-surface px-3 py-2"
          >
            <option value="">All statuses</option>
            {Object.entries(statuses).map(([value, label]) => (
              <option key={value} value={value}>
                {label}
              </option>
            ))}
          </select>
        </FormField>
      </div>
      {failed && <Message>The users could not be loaded.</Message>}
      {shown?.length === 0 && <p>No users match.</p>}
      <ul aria-label="Users" className="flex flex-col gap-3">
        {shown?.map((user) => (
          <UserItem key={user.id} user={user} groups={answer?.groups ?? []} onChanged={reload} />
        ))}
      </ul>
    </PageLayout>
  );
}
