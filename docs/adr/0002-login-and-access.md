# ADR 0002: Login and access control

- Status: Accepted
- Revised by: ADR 0010 (the admin gives tiles to users and groups; the admin interface is not a
  tile; tile settings are on the tile's page)
- Revised by: ADR 0011 (admin grants decide tile access; declared rules bound actions inside a
  granted tile; groups are the global roles)
- Revised by: ADR 0017 (the panel's layout is not database configuration; a tile can be granted
  to a single user)
- Revised by: ADR 0033 (the SMTP settings, password included, may also be stored by an admin on
  the General page, with the password encrypted)
- Revised by: ADR 0037 (a user may be registered without an email address)
- Date: 2026-12-19

## Context

- Most data is public (match calendar, teams, leaders). Login exists mainly so that only the
  right people can change data, e.g. only a team's coach may suggest moving that team's game.
- Some services will hold sensitive data later (board workflow, member mail).
- Users are not technical. Login must be simple, recovery must not need an administrator every
  time, and nobody should have to understand tokens, apps or two-factor codes to get started.
- No self-registration: only people the club adds may log in (requirement from the first customer).
- The panel is reachable without login. Tiles are available, locked or hidden depending on the
  visitor (ADR 0001, ADR 0010 §6).
- Later, other systems may need the same login, most likely Nextcloud for sharing sensitive
  files; Google/Microsoft login or BankID are also possible later.

## Decision

### Start with email address and password, built into the backend

- **Username is the email address.** Non-technical users remember it, and it is the key that
  later login methods (OIDC, Nextcloud, BankID via a broker) can match on.
  (ADR 0037: a user may also be registered with a name only, and cannot log in until an address
  is added.)
- **Accounts are created by an administrator**, never by the user. The new user gets an
  invitation email with a one-time link and sets their own password; nobody else ever knows it.
- **Password rules (NIST style):** at least 10 characters, no rules about symbols or digits,
  passphrases encouraged, common and leaked passwords rejected (local list of common passwords).
  Passwords are stored only as argon2id hashes.
- **Forgot password:** "send me a link" by email; the link works once and expires after 30
  minutes. An administrator can also send a new link. Requires outgoing email (SMTP) from the
  backend. SMTP server, account, sender address and name are configuration (ADR 0003), not code.
  These mails will be sent by skali's one mail sender (ADR 0031).
- **Brute force protection:** rate limiting per account and per IP address with growing delays
  instead of a hard lockout (a hard lockout lets anyone lock out a coach by typing wrong
  passwords). Failed and successful logins go to the audit log.
- **Sessions:** random session id in an HttpOnly, Secure, SameSite=Lax cookie; stored hashed
  in Postgres; new id at login; "stay logged in" for 30 days by default, because users should not
  have to log in often; logout ends the session server-side; an administrator can end all
  sessions of a user. CSRF protection on all writes.
- **Two-factor (TOTP) is not required at the start.** It is planned as optional per user, and
  can be made mandatory for administrators and for sensitive services later.

### Administrator support (lost phone, forgotten password)

- An administrator can: remove a user's passkeys (one or all), end all of a user's sessions
  ("log out everywhere"), send a password reset link, disable or re-enable an account, delete an
  account (ADR 0016).
- An administrator never sets or sees a password; reset links always go to the email address
  already on the account, never to an address given in the request.
- Before resetting, the administrator confirms who is asking (call them, know them); every admin
  action is written to the audit log.
- Users can also do it themselves: "forgot password" by email, and remove their own passkeys
  and sessions on an account page.

### First deployment and the admin interface

- **No default password.** A fixed default admin login (like admin/admin) is a well-known
  attack; nothing in the code or the image contains credentials.
- **Bootstrap with a one-time setup link:** after the first deployment, run
  `skali admin create --email admin@example.org` (wrapped as `just admin-create`), or set
  `BOOTSTRAP_ADMIN_EMAIL` so the backend does it at first start when no admin exists. Either way
  the account gets the `admin` role and a one-time link (emailed, and printed to the server log as a
  fallback) to set the password. The link expires after 24 hours; the command can be rerun.
- **skali itself is configured in the admin interface.** It is not a tile (ADR 0010 §6); only
  admins can use it, and they reach it from the panel:
  - users: invite, disable, groups, scoped roles (e.g. coach of a team), confirm suggested links
    to team pages, reset password, remove passkeys, log out everywhere;
  - panel: per tile turned on or off (in the panel's edit view, ADR 0015), and who gets it
    (single users, groups, all logged-in users, public; also in the edit view, ADR 0017);
  - the look: logo, colours and background (ADR 0017);
  - job schedules and the latest job runs;
  - audit log.
- **A tile's own settings** (e.g. calendar URL, conflict margin) are edited on the tile's page
  by whoever has been given the tile (ADR 0010 §6). Each tile declares its settings as a schema;
  the form is rendered from it and the values are stored in the database.
- **Two kinds of configuration:** deployment settings and secrets (database URL, SMTP password,
  domain) come from environment variables/secrets and are never editable in the browser;
  everything a club would change lives in the database and is edited in skali (the admin
  interface or the tile's page). The panel's layout (sections, order, visibility, name and
  header) is neither: it is not database configuration but part of the build, in the variant's
  panel config (ADR 0017). (Revised by ADR 0033: the SMTP settings may instead be stored by an
  admin, with the password encrypted by the deployment's key.)
- **Seed data for development and tests:** `just db-seed` loads example users (admin, coach,
  board member, user without roles) with known passwords. Refused when the environment is
  production.
- If the first administrator is a role mailbox (for example the secretary's), personal
  accounts with the `admin` role are better later, so the audit log shows which person acted.

### Authorization: roles plus scoped permissions

Tile-level roles are not enough: "coach" must mean "coach *of this team*".

- **Global roles:** e.g. `admin`, `board`, `office`. Give access to whole services. Apart from
  the built-in `admin`, these are **groups** that the admin creates; the admin gives each tile to
  users or groups (ADR 0010 §6, ADR 0017).
- **Scoped roles:** a role on a specific thing, stored generically as
  `(user, role, scope_type, scope_id)`, e.g. `(anna, coach, team, girls-u12-white)`.
  The core owns the table; modules define which scope types and roles they use.
- **Checks in one place:** every module calls a core function like
  `authorize(user, action, resource)` in its domain layer. HTTP handlers and CLI commands do
  not decide permissions themselves.
- **Deny by default:** every route needs login unless the module marks it public; a module's
  public routes are read-only. The only public writes are the platform's own: login, accepting
  an invitation, password reset, and the browser error report (ADR 0009 §7).
- **Tile state per visitor:** the panel API reports each tile as available, login required or no
  permission (shown disabled); a tile can be configured as hidden instead (in the panel
  config, ADR 0017). Display only: the backend checks every call.
- **Linking accounts to public data:** team pages list coaches by name. The system may *suggest*
  "user Anna = leader Anna on team U12", but an administrator confirms the link before it gives
  any permission. Data scraped from a public page never grants rights by itself.
- **Audit log:** who did what and when, for every write and every login.

### Ready for other login methods later

- Login sits behind an internal `AuthProvider` interface. Modules only see "the current user, their
  roles and scopes", never how they logged in.
- Users have a stable internal id; login methods are separate records linked to the user
  (password today; OIDC subject, magic link or BankID later). Adding a method does not change
  user ids, roles or the audit log.
- **If Nextcloud (or another system) needs the same login**, add an identity provider
  (e.g. Authentik, Kanidm or Zitadel) that both this platform and Nextcloud use through OIDC.
  Existing users are matched by email; passwords would then move to the identity provider
  (users set a new one once, or log in with a link).
- Google/Microsoft login or BankID can be added as extra methods, through the identity provider
  or directly.
- **Swedish e-ID (BankID, Freja eID):** added through an e-ID broker that offers OIDC, so it is
  one more login method. Costs money (broker fees, usually monthly plus per login; get quotes
  before deciding). If used, only the link to the user is stored, never the personal identity
  number. Worth it when sensitive services (board workflow, member data) go live, not before.
- **Free stronger option first:** passkeys (log in with the phone's fingerprint or face, or the
  computer's PIN) give phishing-resistant login at no cost and suit non-technical users;
  TOTP as a fallback. Plan: a later step, optional and never required. After a password login
  the user is offered "log in with fingerprint/face next time?"; password and email reset stay
  as the fallback (lost phone, shared computer). Implemented with the `webauthn-rs` crate.

## Consequences

- Positive: simplest setup that works today; no extra service to run; familiar for users.
- Positive: scoped permissions cover the real need (coach of a team) from the start.
- Negative: we store password hashes and own the reset flow, rate limiting and session handling,
  so these must follow the rules above and have tests.
- Negative: outgoing email becomes a dependency (invitations, password reset). Needs an SMTP
  account and correct SPF/DKIM for the sending domain so mail does not land in spam.
- Negative: moving to an identity provider later means a one-time migration of logins.

## Decided

- The first administrator is chosen per deployment (bootstrap, see above).
- Locked tiles are shown to visitors by default; a tile can be configured as hidden instead.
- Mail sender, SMTP account and all other mail settings are configuration (ADR 0003).
  (Revised by ADR 0033: or stored by an admin on the General page.)
