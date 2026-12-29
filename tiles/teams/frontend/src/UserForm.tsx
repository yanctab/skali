import { Button, FormField, Message, SectionTitle, Select } from "@skali/kit";
import { useEffect, useState, type FormEvent } from "react";
import { teamsTexts } from "./texts";

/** An account a coach can be linked to. */
export interface User {
  id: number;
  name: string;
  status: "registered" | "invited" | "active" | "disabled";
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
  onRegister: () => Promise<unknown>;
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

/**
 * One of the users is picked, or for a coach without one a user is registered
 * with the coach's name.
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

  async function run(act: () => Promise<unknown>) {
    if (waiting) return;
    setWaiting(true);
    await act();
    setWaiting(false);
  }

  function submit(event: FormEvent) {
    event.preventDefault();
    if (picked) run(() => onLink(Number(picked)));
    else setMissing(true);
  }

  return (
    <form onSubmit={submit} className="flex flex-col gap-4">
      <FormField
        label={teamsTexts.user}
        hint={registers ? teamsTexts.registerHint(coach.name) : undefined}
        error={missing ? teamsTexts.chooseUserFirst : undefined}
      >
        <Select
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
          <Button variant="secondary" aria-disabled={waiting} onClick={() => run(onRegister)}>
            {teamsTexts.registerUser}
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
