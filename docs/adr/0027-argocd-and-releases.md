# ADR 0027: Argo CD and releases

- Status: Accepted
- Date: 2026-12-25
- Revised: 2026-12-26 (§2): a release no longer opens the version pull request, a person does,
  with `just deploy <version>`. A workflow may open pull requests only when "Allow GitHub Actions
  to create and approve pull requests" is on. That setting holds for every workflow in the repo and
  also lets workflows approve pull requests, which weakens rules that count approvals. It stays off.
- Revised: 2026-12-28 (§1, §2): the work moved to a Gitea on the developer's machine, and GitHub
  only gets what is published. The test environment follows the branch `test` on Gitea, and
  production the version file on `main` on GitHub. So a merged version pull request deploys when
  `main` is published. Production never depends on the developer's machine.
- Revised by: ADR 0035 (§5: how a database is restored and switched to; a real
  deployment's version file is in its own private repo)
- Changes: ADR 0008 (§1b: images locally; §2: image tags; §4: how a new version
  starts and going back), ADR 0026 (§7: the tick guard and what
  production means), ADR 0004 (images, environments). See "Edits made in other documents"
  at the end.

## Context

- This is the second of three deployment steps. In the first, skali runs in a cluster on the
  developer's machine (ADR 0026). In the third it gets a public server.
- Two things are missing: a way to try a change as it would run, and releases. Backups, restore and
  secrets are a step of their own (#541) with a decision record of its own.
- Argo CD is a program in the cluster that keeps what runs equal to what a git repo says. It
  installs skali from the **Helm chart**, the package in `deploy/chart`, filled in with **values**
  such as the address and the images.
- Until there is a public server, no deployment holds real data.

## Decision

### 1. Two environments under Argo CD

| | Test | Production, rehearsed |
|---|---|---|
| Deployment | `skali-demo` | `skali-demo-production` |
| Address | `https://skali-demo.localhost` | `https://skali-demo-production.localhost` |
| Follows | the `test` branch | the version file on `main` |
| Images | built on the developer's machine and loaded into the cluster | released to GHCR, GitHub's image registry |
| Backed up | no | later (#541) |

- **Production means the environment that follows releases.** This replaces ADR 0026 §7, where it
  is whatever runs under Argo CD: test does too.
- **`test` is a disposable branch.** It is rebuilt from `main`, with or without pull requests on
  top, and never merged into `main`.

### 2. A version file, and no production branch

- One file on `main`, the **version file**, names what production runs: a release by its tag, and
  both images by **digest**, a fingerprint of the content that cannot point to anything else later.
  The chart comes from the same tag.
- A person opens a pull request that changes this file, with `just deploy <version>` and their own
  login. **Merging it is what deploys.** Going to another release, older ones too, is the same kind
  of pull request.
- A release is made and nothing more. `just deploy` without a version changes nothing and shows
  what production runs and what is newer.
- Not chosen: a production branch. It would be a second branch that drifts from `main`.

(ADR 0035 P8: this file in skali's repo is the rehearsal's. A real deployment's version file, with
its database's name, is in that deployment's own private repo.)

### 3. Releases

- A release is made only after CI has passed on `main` for that commit, and only when what runs has
  changed.
- Several quick merges give **one** release, for the newest. It includes what was skipped, also in
  its list of changes.
- Numbers follow the commit types: `fix` raises the last, `feat` the middle. A breaking change also
  raises the middle until 1.0. A commit without a type, and `chore` or `refactor` that change what
  runs, raise the last.
- What is released is the `demo` variant, as public images.

### 4. An update waits for a running tick

This is the guard that ADR 0026 §7 asks for.

- A tick holds a shared **lock** in the database while it runs: a mark that lets other ticks run
  but makes `skali migrate` wait.
- `skali migrate` waits at most **5 minutes per try**, then fails. Kubernetes tries again, so skali
  is **down until the tick ends**. This is accepted.
- A tick that starts during a migration ends without doing any work, as today.
- The guard works only when both the old and the new version have it.

### 5. Going back past a migration always means a restore

- `skali migrate` refuses a database that has a migration the build does not know. Going back past
  a migration, harmless or not, therefore needs a database restored to before it.
- Restoring comes with #541. Until then `just deploy` refuses to go back past a migration.
  (ADR 0035 §2: a restore makes a new database, and `just deploy <version> --database <name>`
  switches to it in one merge.)
- This corrects ADR 0008 §4, which allows a plain revert after a migration that the old version
  can live with. A plain revert is enough only when no migration lies between.

### 6. Argo CD follows the version file with an ApplicationSet

In Argo CD, one **Application** is one deployment: where in git to read, and where to
install. An **ApplicationSet** writes Applications from a template. Its "git file generator" reads
fields from a YAML or JSON file in a repo, and looks for changes every 3 minutes by default. It
reads the version file, and never deletes a deployment:

- `applicationsSync: create-update` stops it from deleting an Application. (`create-only` would
  also block updates, which are needed.)
- `preserveResourcesOnDeletion: true` keeps what was installed when an Application goes away all
  the same. This matters because the first setting does not help when the ApplicationSet itself is
  deleted.
- The database is also marked as never to be removed by Argo CD.

**Why.** The version file stays a short file of plain facts.

**Not chosen.** An Application that holds another Application. It is another common way, but the
file that a version pull request changes would then be a piece of Argo CD's own configuration.

**Shown** (#531), since the documentation does not say it outright: the revision to read (the tag)
and the chart's values are filled in from the file's fields. An Application stays, and keeps running,
when the file is not there.

### 7. Production's other values come from the release tag

The values that are not in the version file, such as the address, are read from the release tag, like the chart.

**Why.** Chart and values always fit. The chart refuses values it does not know, so a new value on
`main` would otherwise reach an older chart and stop production's updates. Nothing changes in
production without a merged version pull request.

**Not chosen.** A values file on `main`, followed at once. A setting could then be changed
without a release.

**What it costs.** A change to a setting of production needs a release. Going back to an older
release also goes back to its settings.

## Consequences

- Positive: a change can be run before it is merged, and production changes only by a merge that
  git records.
- Positive: the old and the new version never use the database at once.
- Negative: a long tick keeps skali down during an update.
- Negative: no pull request reminds anyone that there is a newer release.
- Negative: until there are backups, an update with a migration cannot be taken back.
- Negative: two environments and Argo CD need more memory than the first cluster.

## Edits made in other documents (2026-12-25)

- ADR 0008: header line; notes in §1b, §2 and §4.
- ADR 0026: header line; notes in §3 and §7.
- ADR 0004: header note; notes at "Images" and "Decided".
