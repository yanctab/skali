# ADR 0033: The mail settings are set on the General page, once for every tile

- Status: Accepted
- Date: 2026-12-27
- Decided: 2026-12-27, by the developer in PR #748: every open choice as recommended there, and
  as written here
- Changes: ADR 0031 (§1: the settings can also be stored by an admin, and the sender reads them
  at each send), ADR 0002 ("Two kinds of configuration" and "Decided": the SMTP password is no
  longer only a deployment secret), ADR 0003 ("Configuration": the SMTP settings move from the
  deployment's list to both lists), ADR 0018 (§1: `secret-key` is a reserved name). See "Edits
  made in other documents" at the end.

## Context

- skali has one mail sender, which a module reaches through `ctx.mail()` (ADR 0031 §1 and §2).
  That stays, and so does the contract: a tile does not see where the settings come from.
- Today its settings are the deployment's: Helm values `mail.*`, with the password in a Secret,
  read as `SKALI_SMTP_*` (`backend/crates/server/src/config.rs`). The program reads them once, at
  start, and keeps one sender in its state. ADR 0031 §1, ADR 0002 and ADR 0003 say that they are
  not edited in the browser.
- So a club that wants mail needs whoever runs the deployment, and an admin cannot see whether
  mail is set up, or from which address it is sent.
- The developer decided on 2026-12-27 (#747): the mail server is set up in the admin interface,
  on the **General** page, once for the whole deployment. Every tile that sends mail uses it. No
  tile gets mail settings of its own; what a tile sends, to whom and when stays in the tile.
- The General page holds the timezone (ADR 0030) in the one row `skali.general_settings`, read
  with no cache. It has `skali settings timezone` as its command, and its change is audited as
  `settings.timezone_set`.
- The tick is a process of its own: a CronJob starts a new pod for each run. The chart gives the
  API and the tick the same settings (`skali.program` in `deploy/chart/templates/_program.tpl`).
- The local cluster points the chart's `mail` values at Mailpit, `mailpit.mailpit.svc:1025`
  with no encryption (`deploy/cluster/argocd/application.yaml`, `scripts/cluster.sh`).
- skali has no key of its own today. Secrets in git are planned with sops and age (ADR 0004,
  #534), and the record on secrets and backups is still to be written (#542).

## Decision

### 1. One set of mail settings, from the deployment or stored by an admin

- skali has **one set of mail settings**: server, port, encryption (none, STARTTLS or TLS), user,
  password, sender address and sender name, as in ADR 0031 §1, with the same defaults (STARTTLS,
  port 587) and the same rules (a host goes with a sender address, a user with a password, and no
  login without encryption).
- They come from **one of two places, as a whole**, in this order:
  1. **The deployment**, when any `SKALI_SMTP_*` variable is set. Then every setting is the
     deployment's, the stored ones are not used, and the General page shows them without letting
     them be changed. Settings that are only partly filled in still stop skali from starting
     (ADR 0031 §1).
  2. **The stored settings**, set by an admin on the General page or with the command (§6).
  3. Neither: mail is **not set up**, and every send fails with "mail is not configured".
- The two are **never mixed field by field.** A deployment's password with an admin's server
  would be the attack of §3: an admin could point skali at a server of their own and be sent the
  deployment's password.
- The stored settings are kept in a row of their own, `skali.mail_settings`, beside
  `skali.general_settings`, so that the timezone's reads never carry the password.

### 2. The password is encrypted with the deployment's key

- The stored password is **encrypted** in the database with a key that only the deployment has,
  so that a database dump or a backup alone does not give it away.
- **The key:** `SKALI_SECRET_KEY`, 32 random bytes in base64, given to every container that runs
  `skali` (the API and the tick), from a Secret the chart names, as it names the mail password
  today. `skali secret-key new` prints a new one. It is the deployment's one key for what skali
  stores encrypted; the mail password is the first such thing. Where it is kept and backed up is
  the secrets record's (#542), with the other secrets of #534.
- **The cipher:** an AEAD (XChaCha20-Poly1305, from the RustCrypto crate), used by the server
  crate only. What is stored is a version, the key's id (the first bytes of a hash of the key),
  a random nonce and the ciphertext.
- **The password is bound to its server.** Server, port, encryption and user are the associated
  data of the encryption, so a password encrypted for one server does not decrypt for another,
  even if a change to the row went around the rules of §3.
- **With no key**, an admin can store settings without a login (such as a server that takes mail
  from the cluster with no password), but not a password: the page says that the deployment has
  no key.
- **With a key that is not the one the password was stored with** (the key was replaced or lost),
  or with a password that does not decrypt, mail is **not set up**. The page says why, in these
  words: "The password was stored with another key. Type it again." A send fails with "mail is not
  configured", and the log says why, without the password.
- **Replacing the key** is therefore: set the new key, restart, and type the password again. There
  are no two keys at once, for now.
- **Losing the key** costs the password and nothing else; it is typed again, as after a
  replacement.

### 3. The password is never given back

- The password is in **no answer, log, audit entry or error**. The API gives only whether there is
  one.
- A change of **server, port, encryption or user** clears the stored password unless the same
  change gives a new one. So someone with a stolen admin account cannot send the password to a
  server of their own. A change of the sender address or name keeps it.
- Choosing encryption `none` clears the user and the password (ADR 0031 §1).
- A deployment's settings are shown with "a password is set" or not, never the value.

### 4. A change holds at once, without a restart, also for the tick

- **The sender reads the settings at each send**, not at start and not when a context is built: a
  request or a tick that sends nothing costs no query. There is no cache (as ADR 0030 §2).
- So a change holds for the **next send in every replica**, and for a tick that is running: a tick
  that sends after the change uses the new settings, and the next tick run, a new process, does
  too.
- The deployment's settings are read at start, as today; a change to them still needs the pods to
  start again, as any change of Helm values does.
- If the row cannot be read, the send fails with that error. There is no silent fallback.
- The contract does not change. `ctx.mail()` sends through the same sender, MCP tools still get the
  refusing sender (ADR 0031 §2), and `MailError` keeps its kinds.

### 5. The General page has a Mail part

- Beside the timezone: the settings, whether mail is set up and where the settings come from (the
  deployment, stored, or none), and why not when it is not.
- **"Send a test mail to me"** sends the test mail of `skali mail test` to the admin's own address,
  through the saved settings, and shows the result in words an admin can act on, such as "The
  server did not accept the user or the password" or "skali cannot reach
  smtp.club.example:587". No server text that could hold an address is shown (ADR 0031 §3).
- Only an admin sees or changes the settings, as for the timezone.
- Its texts are text files, as the General page's are after #741.

### 6. The admin command

- `skali settings mail --as <admin>` prints the settings in force and where they come from, with
  "a password is set" in place of the password.
- `skali settings mail set --host … [--port …] [--tls none|starttls|tls] [--user …]
  [--password-stdin] --from … [--from-name …] --as <admin>` stores them. The password is read
  from standard input only, never from an argument, which the process list and the shell's
  history would show.
- `skali settings mail clear --as <admin>` removes the stored settings.
- Both are refused while the deployment's settings are in force, and say so.
- `skali mail test --to <address> --as <admin>` stays as it is and sends through whichever
  settings are in force.

### 7. Audit

- Storing is audited as `settings.mail_set`, with `from` and `to` of server, port, encryption,
  user, sender address and sender name, and `password` as `kept`, `set` or `cleared`. Clearing is
  `settings.mail_cleared`. No entry holds the password.
- A test mail is not audited, as no mail is (ADR 0031 §3).

### 8. Which servers may be reached

- **No address is refused, for now.** The server is typed by an admin, as the calendar's, teams'
  and context's addresses already are, and none of those is filtered either. A filter on mail
  alone would protect little, and would refuse the local Mailpit, which has an address inside the
  cluster.
- What an admin learns is kept small: the errors say "cannot reach", "did not accept the login",
  "refused" or "timed out", never the server's own text.
- Limiting what skali may reach from inside the cluster is the deployment's, with a network policy,
  for all of skali at once, in a later record.

### 9. The platform's own mails, later

- Invitations, password links and "forgot password" (ADR 0002, ADR 0031 §5) will use the same
  sender, and so the settings in force, whichever their source.
- They need: the public URL for their links (there already, `SKALI_PUBLIC_URL`); the language in
  force (ADR 0032); the admin's fallback of copying the link when mail is not set up, as today;
  and, for "forgot password", an answer that says neither whether the account exists nor whether
  mail is set up.
- **The first admin's setup link cannot go by stored mail**, since there is no admin yet to store
  the settings. It is still logged at start, and is mailed only when the deployment sets mail.

## Consequences

- Positive: a club sets up mail itself, in the admin interface, and sees whether it works.
- Positive: every tile uses it at once, with no restart and no change to the contract.
- Positive: a deployment that sets mail in Helm works as before, and the local cluster's Mailpit
  too.
- Positive: a database dump or a backup does not give away the mail password.
- Negative: skali has a key to make, keep and back up, and without it mail with a login cannot be
  stored.
- Negative: replacing or losing the key means typing the password again.
- Negative: each send costs a query and a decryption.
- Negative: an admin, or someone with a stolen admin account, can send the club's mail through a
  server of their own choosing (but not get the stored password), and can try which servers
  skali reaches from inside the cluster.
- Negative: while the deployment sets mail, the page cannot change it, so in the local cluster the
  Mail part is shown read-only.
- Negative: the first admin's setup link is mailed only with the deployment's settings.
- Negative: a module id may no longer be `secret-key`, the name of the new command (ADR 0018 §1).

## Edits made in other documents

- ADR 0031: header line; a note in §1 that an admin may store the settings, used as a whole, and
  that the sender reads them at each send.
- ADR 0002: header line; notes in "Two kinds of configuration" and "Decided".
- ADR 0003: header line; a note in "Configuration".
- ADR 0018: header line; a note in §1 that `secret-key` is a reserved name.

`deploy/chart/values.yaml` (the `mail` comment and the key's Secret) and `README.md` (mail in the
local cluster, and the key) describe code, and change with the slices that build it.
