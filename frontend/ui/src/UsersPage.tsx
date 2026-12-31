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
  focusWhenGone,
  rowsBeside,
} from "@skali/kit";
import { useEffect, useState } from "react";
import { AddressForm } from "./AddressForm";
import { client } from "./client";
import { deleteQuestion } from "./deleteQuestion";
import { InviteForm } from "./InviteForm";
import { Reveal } from "./Reveal";
import { useSession } from "./session";
import { SetupLink, type NewLink } from "./SetupLink";
import { usersTexts } from "./texts/users";
import type { Lists } from "./useGroupChange";
import { UserGroups } from "./UserGroups";
import { UserTiles } from "./UserTiles";
import { groupTitles } from "./groupMembers";
import { queryUsers, who } from "./userQuery";
import { userGone, userRefusal } from "./userRefusals";

const statuses: UserStatus[] = ["registered", "invited", "active", "disabled"];

// An account that waits for its owner, or cannot be used, is what to notice
const statusTones = {
  registered: "neutral",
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

/** A change that is asked about, with the button that asked for it. */
type Asked = Change & { from: HTMLElement };

/**
 * A change can take its button away, or the whole row, so where the focus then
 * goes is settled before it: the row's first action, else a row beside it, else
 * the search field.
 */
function keepPlace(from: HTMLElement) {
  const row = from.closest("li");
  const beside = rowsBeside(from);
  focusWhenGone(from, () => [
    row?.querySelector('[role="group"] button'),
    ...beside,
    document.querySelector('input[type="search"]'),
  ]);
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
  const [asking, setAsking] = useState<Asked>();
  const [message, setMessage] = useState<string | null>(null);
  const [waiting, setWaiting] = useState(false);
  const [addressing, setAddressing] = useState(false);
  const name = who(user);
  const registered = user.status === "registered";

  async function attempt(call: () => Promise<void>, failed: string) {
    setMessage(null);
    onGone(null);
    setWaiting(true);
    try {
      await call();
    } catch (error) {
      // The reload has taken this row away
      if (error instanceof ApiError && error.status === 404) {
        onGone(userGone());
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
        onLink({ userId: user.id, email: name, link });
      },
      failed: usersTexts.passwordLinkFailed,
    });

  const addAddress = (email: string) =>
    make({
      call: async () => {
        const added = await client.addAddress(user.id, email);
        setAddressing(false);
        onLink({
          userId: user.id,
          email: added.user.email ?? email,
          link: added.link,
          mail: added.mail,
        });
      },
      failed: usersTexts.addEmailFailed,
    });

  const action = (label: string, change: Change) => (
    <Button
      variant="quiet"
      size="sm"
      aria-disabled={waiting}
      onClick={(event) => {
        const from = event.currentTarget;
        if (change.confirm) {
          setAsking({ ...change, from });
        } else {
          keepPlace(from);
          void make(change);
        }
      }}
    >
      {label}
    </Button>
  );

  return (
    <div className="flex flex-col gap-3">
      <div
        role="group"
        aria-label={usersTexts.actionsFor(name)}
        className="-mx-3 flex flex-wrap gap-2"
      >
        {(registered || user.status === "invited") && (
          <Button
            variant="quiet"
            size="sm"
            aria-disabled={waiting}
            onClick={() => setAddressing(true)}
          >
            {registered ? usersTexts.addEmail : usersTexts.changeEmail}
          </Button>
        )}
        {/* An admin cannot be left without an address */}
        {user.status === "invited" &&
          !user.is_admin &&
          action(usersTexts.removeEmail, {
            call: async () => {
              await client.removeAddress(user.id);
              // Its link has stopped working
              onDeleted(user.id);
            },
            failed: usersTexts.removeEmailFailed,
            confirm: {
              question: usersTexts.removeEmailQuestion(name),
              label: usersTexts.removeEmail,
            },
          })}
        {/* Without an address there is no login to guard, and no admin */}
        {!registered && (
          <Button variant="quiet" size="sm" aria-disabled={waiting} onClick={() => void makeLink()}>
            {usersTexts.passwordLink}
          </Button>
        )}
        {!registered &&
          (user.status === "disabled"
            ? action(usersTexts.reEnable, {
                call: () => client.enableUser(user.id),
                failed: usersTexts.reEnableFailed,
              })
            : action(usersTexts.disable, {
                call: () => client.disableUser(user.id),
                failed: usersTexts.disableFailed,
                confirm: {
                  question: usersTexts.disableQuestion(name),
                  label: usersTexts.disable,
                },
              }))}
        {/* Only an active account can have a session */}
        {user.status === "active" &&
          action(usersTexts.logOutEverywhere, {
            call: () => client.logoutEverywhere(user.id),
            failed: usersTexts.logOutFailed,
            confirm: {
              question: usersTexts.logOutQuestion(name),
              label: usersTexts.logOut,
            },
          })}
        {!registered &&
          (user.is_admin
            ? action(usersTexts.unmakeAdmin, {
                call: () => client.unmakeAdmin(user.id),
                failed: usersTexts.unmakeAdminFailed,
                // With one's own flag, the admin pages go
                ...(user.id === me?.id && {
                  confirm: {
                    question: usersTexts.unmakeOwnQuestion,
                    label: usersTexts.unmakeOwn,
                  },
                }),
              })
            : action(usersTexts.makeAdmin, {
                call: () => client.makeAdmin(user.id),
                failed: usersTexts.makeAdminFailed,
                confirm: {
                  question: usersTexts.makeAdminQuestion(name),
                  label: usersTexts.makeAdmin,
                },
              }))}
        {/* The server refuses to delete one's own account */}
        {user.id !== me?.id &&
          action(usersTexts.delete, {
            call: async () => {
              await client.deleteUser(user.id);
              onDeleted(user.id);
            },
            failed: usersTexts.deleteFailed,
            confirm: {
              question: deleteQuestion(user),
              label: usersTexts.delete,
              destructive: true,
            },
          })}
      </div>
      {addressing && (
        <AddressForm
          email={user.email ?? ""}
          waiting={waiting}
          onSubmit={(email, form) => {
            keepPlace(form);
            void addAddress(email);
          }}
          onCancel={() => setAddressing(false)}
        />
      )}
      {message && <Message>{message}</Message>}
      {asking?.confirm && (
        <ConfirmDialog
          confirmLabel={asking.confirm.label}
          destructive={asking.confirm.destructive}
          onCancel={() => setAsking(undefined)}
          onConfirm={() => {
            setAsking(undefined);
            keepPlace(asking.from);
            void make(asking);
          }}
        >
          {asking.confirm.question}
        </ConfirmDialog>
      )}
    </div>
  );
}

// Exported for tests, which have no server to list users
export function UserItem({ groups, ...props }: UserProps & { groups: Group[] }) {
  const { user, onChanged, onGone } = props;
  const lastLogin =
    user.last_login_at === null
      ? usersTexts.never
      : dateFormat({
          day: "numeric",
          month: "short",
          year: "numeric",
          hour: "2-digit",
          minute: "2-digit",
        }).format(new Date(user.last_login_at));
  return (
    <li tabIndex={-1} className="break-words">
      <Panel>
        <div className="flex flex-col gap-2">
          <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
            <p className="min-w-0 text-tile-title font-semibold">{user.display_name}</p>
            <Badge tone={statusTones[user.status]}>{usersTexts[user.status]}</Badge>
            {user.is_admin && <Badge tone="primary">{usersTexts.admin}</Badge>}
          </div>
          {user.email === null ? <Hint>{usersTexts.noEmail}</Hint> : <p>{user.email}</p>}
          <Hint as="div">
            <p className="flex flex-wrap items-center gap-2">
              {user.groups.length === 0 ? (
                usersTexts.noGroup
              ) : (
                <>
                  <span>{usersTexts.groups}</span>
                  {groupTitles(user.groups, groups).map((title) => (
                    <Badge key={title}>{title}</Badge>
                  ))}
                </>
              )}
            </p>
          </Hint>
          {/* Two of the same name have no address to tell them apart by */}
          {user.status === "registered" && (
            <Hint>
              {usersTexts.added(
                dateFormat({ day: "numeric", month: "short", year: "numeric" }).format(
                  new Date(user.created_at),
                ),
              )}
            </Hint>
          )}
          <Hint>{usersTexts.lastLogin(lastLogin)}</Hint>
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
    <PageLayout title={usersTexts.title} lead={usersTexts.lead}>
      <InviteForm
        onAdded={(link) => {
          if (link) {
            showLink(link);
          }
          void load();
        }}
      />
      <div className="flex flex-col gap-3 sm:flex-row sm:items-end">
        <FormField label={usersTexts.search}>
          <TextInput type="search" value={search} onChange={(e) => setSearch(e.target.value)} />
        </FormField>
        <FormField label={usersTexts.status}>
          <Select
            value={status ?? ""}
            onChange={(e) => setStatus((e.target.value || undefined) as UserStatus | undefined)}
          >
            <option value="">{usersTexts.allStatuses}</option>
            {statuses.map((value) => (
              <option key={value} value={value}>
                {usersTexts[value]}
              </option>
            ))}
          </Select>
        </FormField>
      </div>
      {failed && <Message>{usersTexts.loadFailed}</Message>}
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
              mail={link.mail}
              onDismiss={() => setLinks((kept) => kept.filter((other) => other !== link))}
            />
          ))}
        </div>
      )}
      {shown?.length === 0 && <p>{usersTexts.noMatch}</p>}
      <ul aria-label={usersTexts.title} className="flex flex-col gap-3">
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
