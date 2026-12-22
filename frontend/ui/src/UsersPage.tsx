import type { UserStatus, UserSummary } from "@skali/client";
import { Button, FormField, Message, PageLayout, TextInput } from "@skali/kit";
import { useEffect, useState } from "react";
import { client } from "./client";
import { InviteForm } from "./InviteForm";
import { SetupLink } from "./SetupLink";
import { queryUsers } from "./userQuery";
import { userRefusal } from "./userRefusals";

const statuses: Record<UserStatus, string> = {
  invited: "Invited",
  active: "Active",
  disabled: "Disabled",
};

/** What can be done with one account. */
function UserActions({ user }: { user: UserSummary }) {
  const [link, setLink] = useState<string>();
  const [message, setMessage] = useState<string | null>(null);
  const [waiting, setWaiting] = useState(false);

  async function makeLink() {
    setMessage(null);
    setWaiting(true);
    try {
      setLink((await client.passwordLink(user.id)).link);
    } catch (error) {
      setMessage(userRefusal(error, "Could not make a password link. Try again."));
    } finally {
      setWaiting(false);
    }
  }

  return (
    <div className="mt-3 flex flex-col gap-3">
      <div role="group" aria-label={`Actions for ${user.email}`} className="flex flex-wrap gap-2">
        <Button variant="outline" disabled={waiting} onClick={() => void makeLink()}>
          Password link
        </Button>
      </div>
      {message && <Message>{message}</Message>}
      {link && <SetupLink email={user.email} link={link} />}
    </div>
  );
}

function UserItem({ user }: { user: UserSummary }) {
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
      <UserActions user={user} />
    </li>
  );
}

export function UsersPage() {
  // Null until the server has answered
  const [users, setUsers] = useState<UserSummary[] | null>(null);
  const [failed, setFailed] = useState(false);
  const [search, setSearch] = useState("");
  const [status, setStatus] = useState<UserStatus>();

  async function load() {
    try {
      setUsers(await client.listUsers());
      setFailed(false);
    } catch {
      setFailed(true);
    }
  }

  useEffect(() => {
    void load();
  }, []);

  const shown = users && queryUsers(users, { search, status });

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
          <UserItem key={user.id} user={user} />
        ))}
      </ul>
    </PageLayout>
  );
}
