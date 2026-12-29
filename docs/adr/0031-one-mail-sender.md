# ADR 0031: skali has one mail sender, in the module contract

- Status: Accepted
- Date: 2026-12-26
- Changes: ADR 0018 (§6: mail is no longer the module's own; §1: `mail` is a reserved name),
  ADR 0012 (§2: the context gets a mail call; §3: mail leaves the list of what a module brings
  itself), ADR 0005 (§10: mail is shared code in skali). See "Edits made in other documents" at
  the end.
- Revised by: ADR 0033 (§1: an admin may also store the settings on the General page, with the
  password encrypted; the deployment's settings, when given, are used as a whole; the sender reads
  the settings at each send; §2: `ctx.mail()` also gives a read of the mail's state)
- Revised by: ADR 0034 (§2: the mail call also sends to every admin, `send_to_admins`, without the
  module seeing their addresses)
- Revised by: ADR 0033 (§2: `ctx.mail()` also gives the sender's address, to show a mail before
  it is sent)
- Revised by: ADR 0037 (§2: mail to users by id, and a Reply-To of the person acting in a mail sent
  by hand)

## Context

- skali cannot send mail. ADR 0002 plans outgoing mail (SMTP) for invitations and password links,
  but it was never built: an admin copies the link from the screen and passes it on by hand.
- ADR 0018 §6 leaves mail to each module, so a tile that wants to mail would have to bring its own
  SMTP client and its own SMTP settings.
- The first module that needs mail is `calendar`, to mail its weekend post every week.
- ADR 0012 §3 moves something into skali when it gets a second user. For mail the second user is
  the platform's own mails.

## Decision

### 1. skali owns the SMTP connection

- skali has **one mail sender**, in the server. Modules reach it through the context; the
  platform's own code calls the same sender directly.
- Its settings are **deployment configuration, not code** (ADR 0002): SMTP host, port, TLS mode
  (none, STARTTLS or TLS), user, sender address and sender name are Helm values, and the password
  is in a Secret, read as an environment variable. They are not edited in the admin interface.
  (Revised by ADR 0033: an admin may also store them on the General page. When any
  `SKALI_SMTP_*` variable is set, the deployment's settings are used as a whole and the page
  cannot change them.)
- **Mail is encrypted unless someone chooses otherwise.** With no TLS mode set, skali uses
  STARTTLS, and with no port set, port 587 (the submission port). With mode `none`, skali never
  sends a user or a password.
- With **no mail settings at all**, skali starts as usual and every send fails with "mail is not
  configured".
- With settings that are **only partly filled in**, skali refuses to start and says what is
  missing. A host with no sender address, or a sender address with no host, is such a fault; so
  is a user or a password set together with TLS mode `none`.
- The SMTP client is a third-party crate, used by the server crate only.

### 2. The contract gets a mail call

```rust
ctx.mail().send(Mail {
    to: Vec<String>,                 // 1 to 50 addresses
    subject: String,
    text: String,                    // plain text
    attachments: Vec<Attachment>,    // name, content type, bytes
}).await -> Result<Vec<(String, Result<(), MailError>)>, MailError>
```

- The outer error means that nothing was sent: mail is not configured, or the mail is not valid
  (no address or too many, an address that is not well formed, attachments over 10 MB in all).
  Otherwise there is a result per address.
- **From and Reply-To are always the configured sender.** A module cannot set them.
- There is no HTML body and there are no inline images.
- **The call has no permission of its own:** any module may send, from a route, a command or its
  tick. Who may make a module send is that module's own action and permission.
- **No MCP tool may send mail, for now**, so that an LLM cannot cause a mail to be sent. skali
  keeps it so itself: the context it makes for an MCP tool call carries a sender that refuses
  every mail with "mail is not available to MCP tools", and sends nothing. The refusal holds for
  the context a tool call gets. A module that keeps the context of a route, a command or its tick
  and sends with it from a tool breaks the contract; review catches that. Tools get the same `Ctx` type as routes, so a type of their own would grow the
  contract more than this rule needs. A later decision can change the rule.
- (Revised by ADR 0034: `ctx.mail().send_to_admins(..)` sends the same kind of mail to every
  admin, one each, and gives back how many it reached, never their addresses.)
- `skali-testing` and the server's tests give the context a recording outbox, which a test reads
  back. Nothing is sent.

### 3. How a mail is sent

- **One mail per recipient.** Recipients never see each other's addresses: no shared To, no Cc.
- **Sent at once, with no queue and no retry.** A send connects, sends and returns. What to do
  about a failure is the caller's, as with the tick (ADR 0018).
- **At most 30 seconds per mail.** A mail that takes longer counts as failed for its address.
- **A server that cannot be reached ends the call.** When skali cannot connect to the SMTP
  server, or a mail runs into the 30 seconds, it tries no further address in that call: the
  rest count as failed with the same error. A refusal the server does answer, such as an
  address it does not accept, fails that address only, and the call goes on. So a hanging
  server holds a request or a tick for about 30 seconds, not 50 times that.
- There is no limit beyond the 50 addresses per call, for now.
- **No address in logs.** skali logs one line per `send` call with the module, the number of
  recipients and how many of them failed (ADR 0009, ADR 0016).
- skali writes no audit entry for a mail. The module may.

### 4. Checking the settings

- `skali mail test --to <address> --as <email>` sends a short fixed test mail through the same
  sender and prints the result, with a non-zero exit code on failure. `--as` must be an admin.
- `mail` becomes a reserved name: no module id may equal it (ADR 0018 §1).

### 5. The platform's own mails come later

- Invitations, password links and "forgot password" (ADR 0002) will use **the same sender**. A
  follow-up PRD moves them onto it. Until then they are delivered as now.

## Consequences

- Positive: SMTP is configured once per deployment, and every module that mails works.
- Positive: a module sends with one call and never holds SMTP credentials.
- Negative: the contract grows.
- Negative: any module in a build can send to any address, from the configured sender.
- Negative: a mail that fails is lost unless the caller records it and sends it again.
- Negative: when the server hangs, the addresses after the first timeout are not tried at all.
- Negative: a deployment with half-done mail settings does not start until they are fixed.
- Negative: an LLM cannot have skali send mail, even where that would be useful, until a later
  decision allows it.
- Negative: skali keeps no history of the mails it has sent.

## Edits made in other documents

- ADR 0018: header line; §1 `mail` is a reserved name; §6 mail is no longer the module's own.
- ADR 0012: header line; §2 the context also sends mail; §3 mail leaves the list; a note in the
  consequences.
- ADR 0005: header line; §10 mail is shared code in skali.
- ADR 0002: a pointer from the SMTP requirement to this record.

## Edits made in other documents (2026-12-27)

- By ADR 0034, in this record: header line; note in §2 that the mail call also sends to the
  admins.
