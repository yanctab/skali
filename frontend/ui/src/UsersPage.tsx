import { ApiError, type Group, type UserStatus, type UserSummary } from "@skali/client";
import {
  Badge,
  Button,
  ConfirmDialog,
  FormField,
  Hint,
  Message,
  PageLayout,
  Panel,
  Select,
  TextInput,
  dateFormat,
} from "@skali/kit";
import { useEffect, useState } from "react";
import { client } from "./client";
import { InviteForm } from "./InviteForm";
import { Reveal } from "./Reveal";
import { useSession } from "./session";
import { SetupLink, type NewLink } from "./SetupLink";
import type { Lists } from "./useGroupChange";
import { UserGroups } from "./UserGroups";
import { UserTiles } from "./UserTiles";
import { byTitle } from "./groupMembers";
import { queryUsers } from "./userQuery";
import { userGone, userRefusal } from "./userRefusals";

const statuses: Record<UserStatus, string> = {
  invited: "Invited",
  active: "Active",
  disabled: "Disabled",
};

// An account that waits for its owner, or cannot be used, is what to notice
const statusTones = {
  invited: "accent",
  active: "secondary",
  disabled: "danger",
} as const;

interface Change {
  call: () => Promise<void>;
  /** Shown if the server gives no account of a failure. */
  failed: string;
  /** Asked first, when the change is not to be made by one click. */
  confirm?: { question: string; label: string; destructive?: boolean };
}

interface UserProps {
  user: UserSummary;
  onChanged: () => Promise<Lists | undefined>;
  /** Told what no longer exists, which only the page can go on showing. */
  onGone: (message: string | null) => void;
  /** A new link, for the page to show: a search or filter can hide this row. */
  onLink: (link: NewLink) => void;
  onDeleted: (userId: number) => void;
}

/** What can be done with one account; `onChanged` follows each change, refused or not. */
function UserActions({ user, onChanged, onGone, onLink, onDeleted }: UserProps) {
  const { user: me } = useSession();
  const [asking, setAsking] = useState<Change>();
  const [message, setMessage] = useState<string | null>(null);
  const [waiting, setWaiting] = useState(false);

  async function attempt(call: () => Promise<void>, failed: string) {
    setMessage(null);
    onGone(null);
    setWaiting(true);
    try {
      await call();
    } catch (error) {
      // The reload has taken this row away
      if (error instanceof ApiError && error.status === 404) {
        onGone(userGone);
      } else {
        setMessage(userRefusal(error, failed));
      }
    } finally {
      setWaiting(false);
    }
  }

  // The buttons wait for the list too, so that they never offer what was just done
  const make = ({ call, failed }: Change) => attempt(() => call().finally(onChanged), failed);

  const makeLink = () =>
    make({
      call: async () => {
        const { link } = await client.passwordLink(user.id);
        onLink({ userId: user.id, email: user.email, link });
      },
      failed: "Could not make a password link. Try again.",
    });

  const action = (label: string, change: Change) => (
    <Button
      variant="quiet"
      size="sm"
      disabled={waiting}
      onClick={() => (change.confirm ? setAsking(change) : void make(change))}
    >
      {label}
    </Button>
  );

  return (
    <div className="flex flex-col gap-3">
      <div
        role="group"
        aria-label={`Actions for ${user.email}`}
        className="-mx-3 flex flex-wrap gap-2"
      >
        <Button variant="quiet" size="sm" disabled={waiting} onClick={() => void makeLink()}>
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
        {/* The server refuses to delete one's own account */}
        {user.id !== me?.id &&
          action("Delete", {
            call: async () => {
              await client.deleteUser(user.id);
              onDeleted(user.id);
            },
            failed: "Could not delete the user. Try again.",
            confirm: {
              question: `Delete ${user.email}? Their name, email and logins are erased. This cannot be undone.`,
              label: "Delete",
              destructive: true,
            },
          })}
      </div>
      {message && <Message>{message}</Message>}
      {asking?.confirm && (
        <ConfirmDialog
          confirmLabel={asking.confirm.label}
          destructive={asking.confirm.destructive}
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

function UserItem({ groups, ...props }: UserProps & { groups: Group[] }) {
  const { user, onChanged, onGone } = props;
  const lastLogin =
    user.last_login_at === null
      ? "Never"
      : dateFormat({
          day: "numeric",
          month: "short",
          year: "numeric",
          hour: "2-digit",
          minute: "2-digit",
        }).format(new Date(user.last_login_at));
  return (
    <li className="break-words">
      <Panel>
        <div className="flex flex-col gap-2">
          <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
            <p className="min-w-0 text-tile-title font-semibold">{user.display_name}</p>
            <Badge tone={statusTones[user.status]}>{statuses[user.status]}</Badge>
            {user.is_admin && <Badge tone="primary">Admin</Badge>}
          </div>
          <p>{user.email}</p>
          <Hint as="div">
            <p className="flex flex-wrap items-center gap-2">
              {user.groups.length === 0 ? (
                "In no group"
              ) : (
                <>
                  <span>Groups</span>
                  {byTitle(groups)
                    .filter((group) => user.groups.includes(group.name))
                    .map(({ name }) => (
                      <Badge key={name}>{name}</Badge>
                    ))}
                </>
              )}
            </p>
          </Hint>
          <Hint>Last login: {lastLogin}</Hint>
        </div>
        <UserActions {...props} />
        <div className="flex flex-col gap-3 border-t border-border pt-3">
          <UserGroups user={user} groups={groups} onChanged={onChanged} onGone={onGone} />
          <UserTiles user={user} groups={groups} onChanged={onChanged} onGone={onGone} />
        </div>
      </Panel>
    </li>
  );
}

export function UsersPage() {
  const { refresh } = useSession();
  // Null until the server has answered. Kept together: the groups a user can be
  // added to are told from both
  const [answer, setAnswer] = useState<{ users: UserSummary[]; groups: Group[] } | null>(null);
  const [failed, setFailed] = useState(false);
  const [gone, setGone] = useState<string | null>(null);
  // Each until dismissed
  const [links, setLinks] = useState<NewLink[]>([]);
  const [search, setSearch] = useState("");
  const [status, setStatus] = useState<UserStatus>();

  async function load() {
    try {
      const [users, groups] = await Promise.all([client.listUsers(), client.listGroups()]);
      setAnswer({ users, groups });
      setFailed(false);
      return { users, groups };
    } catch {
      setFailed(true);
    }
  }

  useEffect(() => {
    void load();
  }, []);

  // A change can be to the admin's own account, so who is logged in is asked too
  async function reload() {
    const [lists] = await Promise.all([load(), refresh()]);
    return lists;
  }

  // A user's earlier link has stopped working
  function showLink(link: NewLink) {
    setLinks((kept) => [...kept.filter(({ userId }) => userId !== link.userId), link]);
  }

  const shown = answer && queryUsers(answer.users, { search, status });

  return (
    <PageLayout title="Users" lead="Who can log in, and what each of them may use.">
      <InviteForm
        onInvited={(link) => {
          showLink(link);
          void load();
        }}
      />
      <div className="flex flex-col gap-3 sm:flex-row sm:items-end">
        <FormField label="Search by email or name">
          <TextInput type="search" value={search} onChange={(e) => setSearch(e.target.value)} />
        </FormField>
        <FormField label="Status">
          <Select
            value={status ?? ""}
            onChange={(e) => setStatus((e.target.value || undefined) as UserStatus | undefined)}
          >
            <option value="">All statuses</option>
            {Object.entries(statuses).map(([value, label]) => (
              <option key={value} value={value}>
                {label}
              </option>
            ))}
          </Select>
        </FormField>
      </div>
      {failed && <Message>The users could not be loaded.</Message>}
      {gone && (
        <Reveal>
          <Message>{gone}</Message>
        </Reveal>
      )}
      {links.length > 0 && (
        <div className="flex flex-col gap-3">
          {links.map((link) => (
            <SetupLink
              // A newer link is a new one to show
              key={link.link}
              email={link.email}
              link={link.link}
              onDismiss={() => setLinks((kept) => kept.filter((other) => other !== link))}
            />
          ))}
        </div>
      )}
      {shown?.length === 0 && <p>No users match.</p>}
      <ul aria-label="Users" className="flex flex-col gap-3">
        {shown?.map((user) => (
          <UserItem
            key={user.id}
            user={user}
            groups={answer?.groups ?? []}
            onChanged={reload}
            onGone={setGone}
            onLink={showLink}
            // Its link no longer works, and shows the erased email
            onDeleted={(userId) =>
              setLinks((kept) => kept.filter((link) => link.userId !== userId))
            }
          />
        ))}
      </ul>
    </PageLayout>
  );
}
