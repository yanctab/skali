import { Button, FormField, Message, Note, SectionTitle, Select } from "@skali/kit";
import { useEffect, useRef, useState, type FormEvent } from "react";
import { teamsTexts } from "./texts";

/** An account a coach can be linked to. */
export interface User {
  id: number;
  name: string;
  status: "registered" | "invited" | "active" | "disabled";
  /** Whether it has the very name asked for; only the list of users says it. */
  same_name?: boolean;
}

/** What `GET /admin/users` answers. */
export interface UserList {
  /** Those whose name matches the one asked for come first. */
  users: User[];
  can_register: boolean;
}

const statusName = (status: User["status"]) =>
  ({
    registered: teamsTexts.userRegistered,
    invited: teamsTexts.userInvited,
    active: teamsTexts.userActive,
    disabled: teamsTexts.userDisabled,
  })[status];

interface Choices {
  coach: { name: string; user: User | null };
  onLink: (user: number) => Promise<unknown>;
  /** `newPerson`: the coach is not the user or users who have their name. */
  onRegister: (newPerson: boolean) => Promise<unknown>;
  onUnlink: () => Promise<unknown>;
  onCancel: () => void;
}

interface UserFormProps extends Choices {
  level?: "h2" | "h3";
  readUsers: (name: string) => Promise<UserList>;
}

/** The form that gives a coach their user. */
export function UserForm({ level = "h2", readUsers, ...choices }: UserFormProps) {
  const [read, setRead] = useState<UserList | null>(null);
  const [failed, setFailed] = useState(false);
  const { name } = choices.coach;

  useEffect(() => {
    readUsers(name).then(setRead, () => setFailed(true));
    // Read when the form opens: `readUsers` is another function at each drawing
  }, [name]);

  return (
    <div className="flex max-w-md min-w-0 flex-col gap-4">
      <SectionTitle as={level}>{teamsTexts.userOfCoach(name)}</SectionTitle>
      {read ? (
        <UserChoice {...choices} users={read.users} canRegister={read.can_register} />
      ) : (
        <>
          {failed ? (
            <Message>{teamsTexts.usersLoadFailed}</Message>
          ) : (
            <p role="status">{teamsTexts.readingUsers}</p>
          )}
          <div>
            <Button variant="quiet" onClick={choices.onCancel}>
              {teamsTexts.cancel}
            </Button>
          </div>
        </>
      )}
    </div>
  );
}

/** What is thought of before a user is registered with a name a user has. */
export function SameNameWarning({ users }: { users: User[] }) {
  const named = users.map((user) => teamsTexts.userOption(user.name, statusName(user.status)));
  return <Note tone="warning">{teamsTexts.sameName(named.join(", "))}</Note>;
}

/**
 * One of the users is picked, or for a coach without one a user is registered
 * with the coach's name. When a user has that name, Register warns first.
 */
export function UserChoice({
  coach,
  users,
  canRegister,
  onLink,
  onRegister,
  onUnlink,
  onCancel,
}: Choices & { users: User[]; canRegister: boolean }) {
  const [picked, setPicked] = useState(coach.user ? String(coach.user.id) : "");
  const [missing, setMissing] = useState(false);
  // Not `disabled`, which would drop the focus
  const [waiting, setWaiting] = useState(false);
  const registers = canRegister && !coach.user;
  const sameName = users.filter((user) => user.same_name);
  const [warned, setWarned] = useState(false);
  const list = useRef<HTMLSelectElement>(null);

  async function run(act: () => Promise<unknown>) {
    if (waiting) return;
    setWaiting(true);
    await act();
    setWaiting(false);
  }

  function register() {
    if (warned || sameName.length === 0) {
      run(() => onRegister(warned));
      return;
    }
    setWarned(true);
    setMissing(false);
    // With one user of the name there is no doubt which one is meant
    if (sameName.length === 1) setPicked(String(sameName[0].id));
    // On to the list, so that a second press does not register
    list.current?.focus();
  }

  function submit(event: FormEvent) {
    event.preventDefault();
    if (picked) run(() => onLink(Number(picked)));
    else setMissing(true);
  }

  return (
    <form onSubmit={submit} className="flex flex-col gap-4">
      {warned && (
        // Read out when it appears, which a `Note` alone is not
        <div role="alert">
          <SameNameWarning users={sameName} />
        </div>
      )}
      <FormField
        label={teamsTexts.user}
        hint={registers && !warned ? teamsTexts.registerHint(coach.name) : undefined}
        error={missing ? teamsTexts.chooseUserFirst : undefined}
      >
        <Select
          ref={list}
          autoFocus
          value={picked}
          onChange={(event) => {
            setPicked(event.target.value);
            setMissing(false);
          }}
        >
          <option value="">{teamsTexts.chooseUser}</option>
          {users.map((user) => (
            <option key={user.id} value={user.id}>
              {teamsTexts.userOption(user.name, statusName(user.status))}
            </option>
          ))}
        </Select>
      </FormField>
      <div className="flex flex-wrap gap-2">
        <Button type="submit" aria-disabled={waiting}>
          {teamsTexts.linkUser}
        </Button>
        {registers && (
          <Button variant="secondary" aria-disabled={waiting} onClick={register}>
            {warned ? teamsTexts.registerAnyway : teamsTexts.registerUser}
          </Button>
        )}
        {coach.user && (
          <Button variant="quiet" aria-disabled={waiting} onClick={() => run(onUnlink)}>
            {teamsTexts.removeLink}
          </Button>
        )}
        <Button variant="quiet" onClick={onCancel}>
          {teamsTexts.cancel}
        </Button>
      </div>
    </form>
  );
}
