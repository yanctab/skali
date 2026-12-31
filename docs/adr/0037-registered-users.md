# ADR 0037: A user may be registered without an email address

- Status: Accepted
- Date: 2026-12-29
- Changes: ADR 0002 (the username is the email address; who may get an account),
  ADR 0016 (§6: tiles are told of a deletion), ADR 0022 (there is now a list of users), ADR 0031
  (§2: mail to users by id, and a Reply-To), ADR 0012 (§2: what the contract holds)

## Context

- A club knows its coaches before any of them has asked to log in. PRD F9 ("Game clashes and new
  game times") links each coach in `teams` to a skali user, and an admin has to be able to make that
  user with a name only.
- ADR 0002 has one kind of account: the email address is the username, and a new account gets an
  invitation link.
- `skali.users.email` can already be empty, for deleted accounts (ADR 0016), and is unique when set.
- A tile cannot list users, make one, or mail one. `Ctx::display_names` only gives names for ids
  (ADR 0022).
- A tile is not told when an account is deleted (ADR 0016 §6), which says that a hook gets its own
  record when a tile stores personal data. Coach links, requests and saved links are such data.
  This is that record.

## Options

### How a tile learns that an account is deleted

- **A. A function the module declares, run inside the deletion (recommended).** skali calls it in
  the transaction that erases the account, so the account is erased everywhere or nowhere. A fault
  in one module stops the deletion.
- **B. A database trigger** that each module puts on `skali.users`. Also atomic and needs nothing in
  the contract, but every module then depends on the platform's table, and the logic is hidden.
- **C. A record of deletions that the tick reads.** A faulty module does not stop a deletion, but
  the person's data stays until the next tick, and a missed one stays for good.
- **D. The tile checks its ids now and then.** Nothing new in skali; each tile has to remember, and
  nothing shows when one does not.

A foreign key with `ON DELETE CASCADE` does not help: the account's row stays (ADR 0016 §1).

### How a tile mails a user

- **E. By user id; skali looks up the address (recommended).** A tile never holds an address it did
  not get from a person.
- **F. The tile gets the address** from the list of users and sends as today. Less to build, but
  every tile that mails then reads addresses, and can store them.

### Who may register a user from a tile

- **G. Admins only, checked by skali (recommended).** Accounts stay something an administrator
  makes (ADR 0002).
- **H. Whoever the tile's route allows.** A club could let an office worker without the admin flag
  register coaches, and any tile could make accounts.

## Decision

A, E and G, as the developer decided on 2026-12-29.

### 1. The status `registered`

- A user may have **no email address**. Such an account has the status `registered`.
- `skali.users.email` is **nullable, and unique when set**. An account is without an address exactly
  when it is `registered` or `deleted`; the database holds this.
- A registered user has a display name, which is required when it is made.
- A registered user **cannot log in** and **gets no mail**. It has no password and no one-time link.
  It cannot be `--as`, and it cannot be given a password link.
- It **may be granted tiles**, put in groups and given scoped roles. These do nothing until the user
  is active, and then hold at once.
- It cannot be made an admin, and it cannot be disabled: there is nothing to shut out.
- Only an admin registers a user: on the page for users, with `skali admin users register`, or
  through a tile (§4). It is audited as `user.created`.
- The `skali admin users` commands that name a user by `--email` also take `--id`.

### 2. Adding an address

- An admin adds an email address to a registered user. An address that another account has is
  refused; two accounts are never merged.
- skali then **issues an invitation link** (ADR 0002). The admin is shown the link, and skali also
  mails it to the address when mail is set up (ADR 0031).
- The account becomes `invited`, and **active when the person has set a password**, as any invited
  account. It keeps its id, so its links, grants and roles are kept.
- While the account is `invited`, an admin may correct the address or take it away. Either cancels
  the links already issued. Without an address the account is `registered` again.
- Each step is audited, with no address in the entry.

### 3. Deleting

A registered user is deleted as any account is (ADR 0016): the name is erased, the row stays with
the status `deleted`, and grants, groups and roles go.

### 4. What a tile can do with users

The names below show the shape; the code may settle them.

```rust
// Every account that is not deleted. Those whose name matches `like` come first.
ctx.users().list(like: Option<&str>) -> Vec<User>  // User { id, name, status }
// Those who hold one of the module's own tiles (revised, see below).
ctx.users().holding(tile_id: &str) -> Vec<User>
// A registered user, for a name a person typed. Gives its id.
ctx.users().register(name: &str) -> UserId
```

- `status` is `registered`, `invited`, `active` or `disabled`. There is **no email address**, group,
  role or login time in the answer.
- A name matches ignoring case and extra spaces. The rest of the list follows by name.
- `list` checks no permission, as `display_names` does not. **A route or command that uses it checks
  the actor's permission itself**, before it shows any of the list. It works in routes, commands
  and the tick.
- A tile stores the id only, never the name (ADR 0016, ADR 0022).
- Users are listed with the date each was added (for telling same-name users apart).
- **`register` is refused unless the one acting is an admin.** The route's own permission is checked
  too. The tick cannot register.
- `register` is done on its own, not in the tile's transaction. If the tile then fails to store its
  link, a registered user with no link is left, which an admin can delete.
- Two users may have the same name. `register` does not refuse it.
- All three calls are refused to MCP tools.

Revised on 2026-12-30: a tile may also see **which users hold its own tiles**, never their groups or
other grants.

- `holding` lists a user who has the tile granted directly, is in a granted group, or any user when
  the tile is granted to all logged-in users, each once. A public grant changes nothing: a visitor is
  no user.
- **An admin is listed only when granted the tile like anyone else**, though an admin may use every
  tile.
- A deleted user is never listed. A registered or disabled user is, with that status, and the caller
  picks.
- A tile asks only for its own module's tiles; another tile's id is refused.
- It checks no permission of its own, as `list` does not.

### 5. Telling a tile of a deletion

A module declares one function:

```rust
Module::new("teams").on_user_deleted(forget) // async fn forget(db: &mut PgConnection, user: UserId)
```

- skali runs it for every module of the build that declares one, **inside the transaction that
  erases the account**, with the module's schema as search path. It runs whether the module's tiles
  are on or off, in the browser and with `skali admin`.
- If one fails, nothing is erased, and **the failure is loud**: it goes to the log and to whoever
  deletes, on the page or in the command's output, and both name the module that failed.
- The function changes the module's own tables only. It calls nothing outside the database: no
  mail, no other system.
- **The module removes what is about the person**, such as links, drafts, requests and saved
  settings, names typed into them included. An id that only says who did something may stay, as in
  the audit log.
- A module that stores what a person has written or chosen about themselves must declare the
  function.

### 6. Mail to a user

```rust
ctx.mail().send_to_users(vec![
    MailToUser { to: UserId, subject, text, attachments },  // one per person, 50 at most
]) -> Result<Vec<(UserId, Result<(), MailError>)>, MailError>
```

- The rules of ADR 0031 hold. The tile gets a result per user and **never the address**.
- A user who is registered, disabled or deleted, or an id with no account, gets no mail: the result
  is "no address". An invited user has an address and gets the mail.
- One call holds different texts for different people, so that a server that hangs holds the caller
  once, not once per person.
- An address the tile may read, such as one an admin typed into the tile's settings, is mailed with
  `send`, as today.
- **A mail that a person sends by hand may carry a Reply-To, and only the address of that
  person.** The tile asks for it and never sees the address: `ctx.mail().reply_to_actor().send(..)`.
  It is refused when the system acts: the tick, notices of a held mail and every other automatic
  mail use the configured sender, the club's address, as Reply-To. From is always the sender.

This serves Send request (to the handler's address, replying to the coach) and Send to coaches (to
user ids).

## Decided by the developer

On 2026-12-29:

- A: a module's `on_user_deleted` runs inside the transaction that erases the account (§5).
- E: a tile mails a user by id, and skali looks up the address (§6).
- G: only an admin registers a user, also through a tile, and skali checks it (§1, §4).
- `ctx.users().list()` gives id, name and status, checks no permission of its own and is refused to
  MCP tools. A route or command that uses it checks the actor's permission itself (§4).
- One failing hook stops the deletion. The failure is loud: it goes to the log and to whoever
  deletes, and names the module that failed (§5).
- Reply-To of the person acting only in a mail that person sends by hand. Automatic mails use the
  club's address (§6).

## Example

Ann, an admin of Example Club, opens the Teams page of `teams-admin`. The coach Bo has no user. Ann
searches the name, finds nobody and chooses Register: `teams` calls `register("Bo Berg")` and stores
the id on the coach. A change to one of Bo's games is later sent to the coaches, and the handler sees
that Bo got no mail. Bo asks for an account; Ann adds his address, he sets a password, and he sees
his own games as Bo's linked user. If Ann deletes him, `teams` removes the link in the same
transaction and the coach is marked as without a user again.

## Consequences

- Positive: a club can list all its coaches as users before any of them logs in.
- Positive: tiles work with ids and names; addresses stay in the platform.
- Positive: a deletion reaches the tiles' rows or does not happen.
- Negative: the contract grows by a list, a way to make accounts, a hook and two mail calls.
- Negative: any code of a tile in the build can list the names of all users.
- Negative: one faulty tile stops every deletion until it is fixed.
- Negative: a tile that stores personal data and declares no function keeps it; only review sees it.
- Negative: a row that a tile writes while the account is being deleted can survive the deletion, so
  a tile treats an id that is not in the list of users as no user.
- Negative: a mail sent by hand with Reply-To shows the sender's own address to whoever gets it.
- Negative: two users with the same name and status look alike to a tile.

## Not decided here

- How a tile gets another tile's data, such as the coaches of a team: the record on modules that
  need each other (ADR 0036).
- How the page for users offers a choice of teams when a user is added.
- When a tile links a user by name on its own, such as during an import.
- Moving invitations and password links onto the mail sender (ADR 0031 §5), beyond §2.
- Changing the address of an active account.

## When accepted

No code comes with this record. The slice that links coaches to users builds §1 to §5: the change of
the database, the refusals, the page and the commands, `ctx.users()`, `on_user_deleted` and their
support in `skali-testing`. It must also make deleting an account without an address work, since
`erase_account` reads the address as always present. `calendar` then declares the hook for its saved
filters, which stay after a deletion today. §6 is built by the slice that sends the first such mail.
The lines this record adds to ADR 0002, 0012, 0016, 0022 and 0031 are already final.
