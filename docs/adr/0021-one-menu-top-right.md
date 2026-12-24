# ADR 0021: One menu at the top right; edit view started from it

- Status: Accepted
- Date: 2026-12-24
- Changes: ADR 0015 (§1)

## Context

- An admin's menu bar differs from a member's: a row of admin entries on the left, Account and Log
  out on the right, and an Edit switch on its own on the panel.
- The admin's tools are then in three places, and the admin's panel looks unlike what members get.

## Decision

### 1. The menu bar has one dropdown

- The bar has the logo and name on the left, and the logo leads to the panel, so the panel has no
  menu entry. The link back to the panel on other pages stays.
- Every logged-in user has one button at the top right, with the user's name and an avatar of
  their initials, or only the avatar on a narrow screen. It opens a dropdown with *Account* and
  *Log out*.
- The admin pages are entries in that dropdown, in a group "Admin" that only an admin has.
- A visitor has no menu, only the *Log in* button.
- ADR 0012's rule stays: tiles never add menu entries. A tile's configuration that is for admins
  only stays a tile in the panel's Settings section (ADR 0012 §4).

### 2. Edit view is started and stopped from the menu and the editing bar

- This replaces "It is a switch on the panel" in ADR 0015 §1. The menu starts edit view, and
  stops it. While edit view is on, an editing bar on the panel stops it too.
- Everything else in ADR 0015 §1 stays: edit view is held by the page only, it is not saved and
  not part of the address, it is off each time the page is loaded, and it is an admin's view.

## Consequences

- Positive: an admin's tools are in one place, and the menu bar is the same for everyone.
- Positive: one dropdown works at every width.
- Negative: every admin page is one click further away than as an entry in the bar.
