# ADR 0016: Deleting an account means anonymising it

- Status: Accepted
- Revised by: ADR 0017 (§2: tile grants to the user are erased)
- Revised by: ADR 0037 (§5: a module is told of a deletion and removes its own rows)
- Date: 2026-12-23
- Changes: ADR 0002 (the admin's powers; the audit log's erasure step)

## Context

- ADR 0002 lets an admin disable an account, but not delete it. The person's email, name,
  password hash and sessions then stay in the database for good.
- An organization needs deletion for people who leave, for accounts invited by mistake, and to
  honour a request to erase personal data. Deployments run in the EU (ADR 0004), so such requests
  must be met.
- Many tables refer to the user: who acted in the audit log, who created or last changed an
  account, who issued a one-time link. None of these references has a delete rule.
- The audit log must keep showing who did what and when (ADR 0002), but its entries also hold
  emails and names.

## Decision

### 1. The account is anonymised, its row stays

- An admin can **delete an account**. This joins the admin's powers in ADR 0002. In the browser
  and with `skali admin` it is the same action, with the same refusals and the same audit entry.
- Deleting erases the personal data and keeps the row with its id. The status becomes `deleted`
  and the time of deletion is stored.
- Removing the row is rejected. Every reference to it would have to be set to null, and with that
  the audit log would lose who did what, and an account would lose who invited it.
- Everywhere else a deleted account counts as not found: it is in no list, and no admin action
  reaches it.

### 2. What is erased and what is kept

| Erased | How |
|---|---|
| Email and display name | set to NULL |
| Admin flag | set to false |
| Time of the last login | set to NULL |
| Password credential | removed |
| Every session, with its IP address and user agent | removed |
| Every one-time link to the account, used or not | removed |
| Group memberships and scoped roles | removed |
| Tile grants to the user | removed |
| The login throttle counter of the old email | removed |
| Email and display name in older audit entries | removed as in §3 |

| Kept | Why |
|---|---|
| The row: its id, status `deleted`, the time of deletion, and when and by whom it was created and changed | what the person did stays tied to one id |
| Audit entries: ids, actions, targets, times and IP addresses | a security record of who did what |

All of it happens in one transaction: an account is erased completely or not at all.

### 3. The audit log is append-only, with one exception

- Entries of the audit log are added, never changed or removed. **The one exception is the
  deletion of an account.**
- On deletion, the keys `email` and `display_name` are removed from the `details` of every older
  entry where
  - the user is the target, or
  - the details carry the user's old email, such as a login.
- Being the actor is not enough: such an entry can describe someone else. When an admin is
  deleted, the entries of the people they invited keep those people's email and name.
- One kind of entry has the email outside its details: `admin.bootstrapped`, written for the first
  admin, has it as the target's id. There the email is replaced by the user's id.
- Nothing else in an entry changes. Its id, actor, action, time, IP address, the other details and
  every other target stay.
- Each deletion is itself audited as `user.deleted`, with the acting admin as actor, the deleted
  user's id as target and empty details.

### 4. Two refusals

Both are answered with status 409 and a reason:

- `last_admin`: the account is the only active admin. Two admins who delete each other at the
  same time leave one.
- `own_account`: an admin cannot delete their own account. Another admin has to.

### 5. Deletion is permanent

- There is no undo. An admin who may want the account back disables it instead.
- The email can be invited again. That makes a new account with a new id, with no tie to the old
  one.
- There is no self-service deletion, and disabled accounts are not deleted automatically.
- The UI has no label for a deleted user, because it has no audit page yet.

### 6. Tiles are not told

- skali sends a tile no signal when an account is deleted. The module contract stays small
  (ADR 0012); a hook gets its own decision record when a tile stores personal data.
- **What a tile author must know:** a stored user id stays valid as a number, but after a deletion
  it no longer resolves to a user. A tile has to cope with that.
  (ADR 0037: a module declares a function that skali runs inside the deletion, to remove what
  the module holds about the person.)
- A tile that copies a user's email or name is itself responsible for erasing it. Storing only the
  user's id avoids this.

## Example

Ann is an admin of a club and deletes Bob, who was a coach with id 12. Bob's email and name are
gone, and his next request is anonymous. The audit log still shows that user 12 logged in on a
given day and from which address, but not that user 12 was Bob. When Bob returns a year later, Ann
invites the same email and he gets a new id.

## Consequences

- Positive: a request to erase personal data can be met without editing the database by hand, and
  this record says what to answer.
- Positive: who did what stays traceable to one id.
- Negative: the audit log can be changed in one case, so the code for it needs a test.
- Negative: IP addresses stay in the audit log. An answer to an erasure request has to say so.
- Negative: only what is there at the time is erased. A later login attempt with the old email is
  logged with that email, like one with any unknown email.
- Negative: backups made before the deletion still hold the data until they age out. After
  restoring one, later deletions have to be made again.
- Negative: data that a tile copied stays until the tile erases it.
