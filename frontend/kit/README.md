# The kit catalogue

`@skali/kit` is what a page is designed from, a tile's or the panel app's
([ADR 0019](../../docs/adr/0019-colour-roles-and-form-language.md)). Choose
from this list. A look it lacks is added to the kit, with its entry here; it
is not made up on one page. Before writing any page, load the frontend-design
skill, then read [`DESIGN.md`](DESIGN.md).

The "use when" lines are recommendations. The design decision belongs to the
frontend-design skill.

The exports are those of [`src/index.ts`](src/index.ts); each component's
file says what its props mean.

## Texts

No text a person reads is written into a page, and `just lint` refuses one that
is: each module keeps its texts in `texts/{en,sv,index}.ts`, as the kit does in
[`src/texts`](src/texts/en.ts)
([ADR 0032](../../docs/adr/0032-interface-language.md)). `en.ts` is the master.
`sv.ts` is typed `typeof en` and keeps its order, so that the type check refuses
a missing, extra or misspelt text. `index.ts` joins them:

```ts
export const myTexts = texts({ en, sv });
```

A page asks for `myTexts.cancel`, and one with a number in it is a small
function, `myTexts.eventCount(3)`. Ask where the text is shown, never in a
constant outside a component: the language is not known yet. Swedish words are
those of [the terms](../../docs/swedish-terms.md). The kit's own parts write
their own texts in the language in force.

A tile may have **one language only**, which is shown whatever the setting is.
It has `en.ts`, the master file, and `index.ts` hands it to a form of its own:

```ts
export const myTexts = oneLanguageTexts(en);
```

This is for a variant's own tiles, and `just new-tile` writes it there. skali's
tiles have both languages, which `just test` checks, also for each tile's title and description
on the panel. A tile that gets its second
language adds `sv.ts` and joins the two with `texts`.

## Surfaces

A component belongs on a light or on a dark surface. `surface-dark` and
`surface-light` set a surface's background, text colour and focus ring in one
go; use them rather than setting the three yourself.

- **Light**: the `bg-page` background and the panels on it. Most admin pages
  and forms are here.
- **Dark**: the band under the menu bar and the panel of tiles. What can be
  used there is glass with depth; what cannot lies flat.

The menu bar and what is under it, the band or the panel of tiles, are one
dark surface: the glow runs on behind the bar, and no line shows between them.
The kit and the panel app see to it; a page does nothing.

The footer is the same way one with what it stands on: the light page, or the
foot of the panel of tiles. It is at the foot of the window on a short page and
after the content on a long one.

The first `Panel` of a page overlaps the band. To get that, on every view of
the page:

- **Begin the content with a `Panel`**, or with a part that begins with one, at
  most three plain elements deep, two in a tab. In `PageLayout`'s `tabs`, each
  tab's content does.
- **Put nothing before it**: no heading, intro text, `Message`, status line or
  `ConfirmDialog`, also an empty one. Say what the page is for in `lead`; put a
  message or a status in the panel or after it.
- **Give a state a panel too**: an empty list, and what is shown while the page
  is being read, stand in a `Panel`.

The band is as high whatever comes first, so it does not jump between tabs.
Content that begins with something else stays below the band.

## Page structure

| Component              | Surface                               | Use when                                                                                                                                                                                                                                                                                                                                                                                                     |
| ---------------------- | ------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `PageLayout`           | brings its own                        | Every page: `title` on the dark band, `lead`, a line on what the page is for, under it, `actions` at the end of the title's row (after the lead on a phone), and `foot` or `tabs` at the foot of the band: a few counts, or the page's main views. The content goes below, its parts spaced for you. Add no outer spacing around it.                                                                         |
| `PanelSurface`         | dark                                  | The panel of tiles, the page someone starts from: both glows, down to the foot of the window. `roomBelow` while a box is open under the last row. Every other page is a `PageLayout`.                                                                                                                                                                                                                        |
| `Hero`                 | dark                                  | The panel is welcomed with a title in the largest type: `eyebrow`, `title`, `lead` and what follows as children. `as="p"` where it is only shown, as in the theme's sample.                                                                                                                                                                                                                                  |
| `TileGrid`             | dark                                  | Tiles are laid out, each in an `<li>`, under the name of their group.                                                                                                                                                                                                                                                                                                                                        |
| `SectionTitle`         | either                                | A part of a page needs a heading: `as="h2"` (default) under the page's title, `as="h3"` within an `h2`'s part. Its `id` is for `aria-labelledby` or a `#` link. On a light surface, `icon` and `tone` draw an `IconChip` before it, to say what kind of part it is.                                                                                                                                          |
| `Eyebrow`              | `on="light"` (default) or `on="dark"` | A few words over a title say what kind of thing follows, in sentence case. Leave it out when the title says enough.                                                                                                                                                                                                                                                                                          |
| `Panel`                | light                                 | Things belong together on a light page: a form, a list, one thing of several.                                                                                                                                                                                                                                                                                                                                |
| `Panel clickable`      | light                                 | The whole panel leads somewhere. `clickable` is only for a panel inside a link or a button, and such a panel must have it.                                                                                                                                                                                                                                                                                   |
| `Card`                 | dark                                  | One tile of a grid of places to go. It takes `icon`, `title`, `description`, `sign`, `status`, `badge`, `disabled`, `switchedOff` and `selected`; to make it lead somewhere, put it in a link or button. A `disabled` or `switchedOff` one lies flat.                                                                                                                                                        |
| `RowList`, `Row`       | light                                 | Like things are read one under the other, each led by a time or the like. `Row` sets the look of the `lead` itself; a second line in it is a `LeadNote`. `struck` for what is off; say so in a mark too. `onOpen` for a row that can be opened: its title is a button and a tap anywhere on the row is one.                                                                                                  |
| `LeadNote`             | light                                 | A second, smaller line stands in a row's `lead`, such as when something ends or what its date means.                                                                                                                                                                                                                                                                                                         |
| `KeyLines`             | light                                 | A few short lines are the whole matter of a panel and read at a glance, such as the dates something is about. Each is an `<li>`.                                                                                                                                                                                                                                                                             |
| `PlainText`            | light                                 | A long text is read as it was written, its line breaks kept, such as a document as an LLM gets it.                                                                                                                                                                                                                                                                                                           |
| `Summary`              | light                                 | A part of a page is opened only when asked for: `<Summary>` is the first child of a `<details>`, and its words the heading.                                                                                                                                                                                                                                                                                  |
| `Popover`              | light                                 | A few settings of one thing open over the page, on it. `title` and `notices` stay in view. It is a dialog; closing it is the caller's.                                                                                                                                                                                                                                                                       |
| `PictureFrame`         | light                                 | A picture is shown as it is, such as an uploaded or a drawn one: an edge as wide as the picture. What is laid over the picture goes in with it.                                                                                                                                                                                                                                                              |
| `Preview`              | either                                | A page or a part is shown as it would look, in a frame, such as the theme's sample.                                                                                                                                                                                                                                                                                                                          |
| `Tabs`                 | `on="light"` (default) or `on="dark"` | A part of a page has a few views of the same subject, and one is read at a time; a page's main views are `PageLayout`'s `tabs`. A hidden view keeps what was typed in it. `selected` and `onSelect` let the page open a view itself. `on="dark"` is for a dark surface. A tab with `marked` has a dot: use it while something in that view needs doing, and say what in `marked`, which screen readers hear. |
| `Menu`                 | dark                                  | Whose menu the bar holds: a button with the name and initials that opens links and actions, in groups. There is one, in the menu bar; a page does not add its own.                                                                                                                                                                                                                                           |
| `TopBar`, `brandClass` | dark                                  | The one bar at the top, with the link home. It is the panel app's; a page does not add its own.                                                                                                                                                                                                                                                                                                              |
| `PageFooter`           | either                                | The foot of every page: the logo and "by skáli", centred. It is the panel app's; a page does not add its own. It has no surface: it stands on the page, or on the foot of `PanelSurface`, which leaves room for it.                                                                                                                                                                                          |

A `Card`'s `badge` is a few words at its foot, drawn as a dark `Badge`, such
as who has access. `badgeTone="accent"` when it says that something needs
doing.

A link or button around a `Card` takes `cardTargetClass`, one around a
`Panel clickable` takes `panelTargetClass`.

## Calendars

A grid shows `GridEvent`s: each has a title, a time, a `kind` by name and the
`tone` that colours it (`primary`, `secondary`, `accent` or `neutral`). Keep one
tone for one kind. Times are shown as written, in no other timezone.
`lastDay(startsAt, endsAt)` is the last day an event is on; `monday(date)` and
`addDays(date, days)` give other days.

| Component   | Surface | Use when                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| ----------- | ------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `MonthGrid` | light   | A whole month is seen at once: each day shows its first `limit` events and "+N more", or a dot for each kind where it is narrow, and `onPickDay` is called when a day is tapped. An event with `onOpen` is a button of its own where events are written: a tap on it calls that, a tap elsewhere on the day still `onPickDay`. It is a panel of its own. `monthDays(month)` gives the days it shows, to read the events of.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          |
| `TimeGrid`  | light   | The events of one day, or the seven of a week, are read against the hours. No event is cut: an hour is as high as what is written in it asks for. Those that overlap stand one under the other, each in the column's full width; a day view of 42rem or more sets them side by side. Give a week `onPickDay` and three or more at the same time are one button with their time, number ("3 games" where each has `game`, as the count of a `MonthGrid` day then says) and the marks of all of them, which calls it to show the day. Where the grid has under 56rem, a long word in an event breaks at a syllable with a hyphen, in the language of the page's `lang`; list the names that are in another language in an event's `names`, with their `lang`. All-day ones and those over more than a day sit in a row at the top. Where the grid has under 42rem a week is a list by day instead of seven columns; give `fallback` for a list of your own, such as one whose rows have buttons (`null` for nothing while the events are read). With `onPickTime` a tap on an empty hour calls it with the day and the time, such as to add an event then; offer the same by a button too. An event with `onOpen` is a button that calls it; one without is none. Those folded into a counting button are not reached so: offer what `onOpen` does elsewhere too. It is a panel of its own: don't put it in a `Panel`. |

## Marks on an event

Something wrong, a request and a team are told by three shapes, so that one
event can carry all three ([`DESIGN.md`](DESIGN.md)). A `GridEvent` takes them
as `clash`, `request` and `colour`, and a `Row` under the same names; both
grids, and the row, then draw them themselves, with the request's outline round
the event or row. A month that is too narrow for words shows a warning sign for
a clash and a speech bubble for a request, and the day's button says the words.
In a day or a week a marked event is drawn as at least an hour and a half, so
that its marks can be read, and higher where what it says asks for more. Where the request mark's words do not fit, in any
view, it leaves out the new time, and then the word, and is its icon alone; it
never breaks a word. Its words are its tooltip and its name for a screen reader,
and in the event's name. A team's colour dot stays on the line of the name or
title it belongs to. The team colours are fixed and stay the same in every
theme.

A `GridEvent` with `outline` has no fill, only its request's outline: use it
for where something is to go and is not yet, such as the new time of an accepted
request. Give it a `request`, and say what it is in its `detail`. A `Row` has no
fill, and needs nothing.

A `GridEvent`'s `tone` colours it by its kind, with a key under a month. Where
the colour tells something else, such as whose it is, give every event the tone
`neutral` and `writeKind`: a day and a week then write the kind on the event.
A month writes none, so that its days stay low, and has no key for it.

| Component     | Surface | Use when                                                                                                                                                                                                                                                                                                                  |
| ------------- | ------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `ClashMark`   | light   | Something is wrong with when an event is. `kind` is `clash`, `tight`, `same-cup` (the mildest, and the quietest), `not-final` (a clash that may change, as the time is not final yet) or `no-coach`: a filled block with that word. `clashWord(kind)` is the word alone, for a sentence about a clash that is not marked. |
| `RequestMark` | light   | A request about an event stands somewhere. `state` is `draft`, `requested`, `in-progress`, `accepted`, `declined` or `to-review`: an outlined pill with an icon and the word, its icon alone where the word does not fit. `movesTo` is the new time of an accepted one, as written.                                       |
| `ColourDot`   | either  | A team is told apart by its colour, beside its name and on its line, as the grids and the row hold it. `colour` is 1 to 16 (`TeamColour`), and `teamColours` is the set in the order to hand them out; `on="dark"` on the hero. It says nothing to a screen reader.                                                       |

## Looking closer

| Component    | Surface | Use when                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| ------------ | ------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `DetailPane` | light   | One of many things is read closer while the others stay in view, such as an event of a calendar. It wraps the content it stands beside (its children): `detail` is shown under `title` while `open`, in a column beside the content where the window is 70rem or more, and else as a sheet from the foot, as at 1024 px: from 70rem the content keeps the 42rem a week's grid needs beside the pane. `aside` stands in that column while nothing is open (under the content where narrow). Escape, a tap outside and its button call `onClose`, unless `holds` answers true first, such as for a form with something typed: the pane then stays and the tap does nothing else, and you ask before you close it; once it has closed, the focus goes back to the button, link or row of the content that opened it, unless a tap gave it to something else. The content is its children and the pane's own is `detail`, since the pane lays out both: it wraps the content to set it beside or under itself. |

## Buttons

`Button` is `type="button"` unless told otherwise: give a form's button
`type="submit"`.

While a change is saved, give the button that waits `aria-disabled`, not
`disabled`: `disabled` takes the keyboard focus off it. It looks the same, a
screen reader says it is unavailable, and it takes no press, so that neither it
nor Enter in a field of its form sends anything. The page adds no guard of its
own for that. A file field, `<TextInput type="file">`, waits the same way: it
opens no dialog and takes no dropped file. `disabled` is for what cannot be used
for another reason, such as Sync now before an address is saved.

Give the button whose own press is being saved `aria-busy` too, which tells a
screen reader that it is at work. Others that wait with it get `aria-disabled`
alone.

Where a change takes away what has the focus, the button itself, its row or its
form, say before the change where the focus goes:

| Export                         | Use when                                                                                                                                                  |
| ------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `focusWhenGone(from, instead)` | A change may take `from` off the page. Once it is gone, the focus goes to the first of `instead()` still there, unless it has gone elsewhere.             |
| `rowsBeside(from)`             | The row of a list is removed: the rows after and before it, for `instead()`. Give the rows `tabIndex={-1}`, so that nothing is pressed by a second Enter. |

`ConfirmDialog` gives the focus back to what had it when it closes.

A button is round and flat: under the pointer its fill or tint changes and,
except for `ghost` and `quiet`, it lifts. In `md` and `lg` it is at least a
finger high.

| Variant                       | Use when                                                                                                  |
| ----------------------------- | --------------------------------------------------------------------------------------------------------- |
| `variant="accent"`            | It is the one call to action of a view; don't put two side by side.                                       |
| `variant="primary"` (default) | It is the main action of a form or a page, such as saving.                                                |
| `variant="secondary"`         | A second action stands beside the main one and still has to be seen.                                      |
| `variant="outline"`           | A careful first step stands on a light surface before the real one, such as "To me first": only its edge. |
| `variant="ghost"`             | It is on a dark surface or the band; it takes their text colour.                                          |
| `variant="quiet"`             | It is the least of the actions, on a light surface: cancel, remove and the like.                          |
| `variant="danger"`            | What it does cannot be undone.                                                                            |

| Size                  | Use when                                                   |
| --------------------- | ---------------------------------------------------------- |
| `size="sm"`           | Room is short, such as in the menu bar or a row of a list. |
| `size="md"` (default) | Nothing says otherwise.                                    |
| `size="lg"`           | It is the call to action under a large heading.            |

| Export                       | Use when                                                                                                                                 |
| ---------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------- |
| `Button`                     | Something happens on the page. `trailingIcon` adds a small picture after the words, such as an arrow, which must say nothing of its own. |
| `buttonClass(variant, size)` | A link is to look like a button. Add `no-underline`, and for `ghost` also the surface's text colour, such as `text-on-hero`.             |
| `ButtonVariant`              | A type: your own code passes a variant on.                                                                                               |
| `ButtonSize`                 | A type: your own code passes a size on.                                                                                                  |

`Button`, `TextInput`, `TextArea` and `Select` set their look with `className`: passing
one of your own replaces the look. Wrap them to place them.

## Forms

A box to write or choose in has the edge colour `field`, the radius
`rounded-field` and is at least a finger high; `CopyField`'s box is the same.
A `Checkbox` or `Switch` is a row a finger high, its box beside the middle of
its words. A box that is read only, `CopyField`'s among them, is grey, with a
faint edge and quiet text. A disabled `Select` is grey too: it is how a choice is
shown that is only to be read.

| Component      | Use when                                                                                                                                                                                                                                                                                                       |
| -------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `FormField`    | A `TextInput`, `TextArea` or `Select` needs its `label`, which is always. `hint` says what helps to fill it in, `error` what is wrong with the value.                                                                                                                                                          |
| `TextInput`    | Something is typed.                                                                                                                                                                                                                                                                                            |
| `TextArea`     | Several lines are typed, such as a list with one value a line.                                                                                                                                                                                                                                                 |
| `Select`       | One is chosen from a list; its children are `<option>`s.                                                                                                                                                                                                                                                       |
| `MultiSelect`  | Several are chosen from a long list, in a dropdown that narrows as one types. It has its own `label`. `colours` puts a team's dot beside each name that has one.                                                                                                                                               |
| `CoachChips`   | A few people are picked from many by typing a name: each pick stands as a chip that a tap removes. It has its own `label`.                                                                                                                                                                                     |
| `PersonSelect` | One person is picked from many by typing a name, such as a user: the single-choice sibling of `MultiSelect`. Each listed one has a `detail` that tells two of one name apart. What is typed and not picked stays in the field, for a page that keeps it as a name. It has its own `label`, `hint` and `error`. |
| `Checkbox`     | A yes or no is one of several, or is sent with its form. It has its own `label`: don't put it in a `FormField`.                                                                                                                                                                                                |
| `Switch`       | A yes or no takes effect as soon as it is changed. It has its own `label`: don't put it in a `FormField`.                                                                                                                                                                                                      |
| `CopyField`    | A value is to be passed on, such as a link: read only, with a button that copies it. For light surfaces.                                                                                                                                                                                                       |

While a `Switch`'s change is saved, give it `aria-disabled` and ignore changes:
`disabled` would take the keyboard focus off it. `disabled` is for a switch that
cannot be used at all, such as one for an image that is not uploaded yet.

## Messages and questions

| Component                   | Use when                                                                                                                                                                                                                                                                                 |
| --------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `Message`                   | Something went wrong. It is a box of its own with an icon, on either surface, and screen readers read it out at once. Say what happened and what to do.                                                                                                                                  |
| `Note`                      | On a dark surface, there is something to know and nothing has gone wrong. It lies flat: it is not a thing to use.                                                                                                                                                                        |
| `Note tone="error"`         | On a light surface, something known beforehand stands in the way, such as why a mail cannot be sent. It stands where it matters and is not read out as it appears; what just went wrong is a `Message`.                                                                                  |
| `Note tone="warning"`       | On a light surface, something is to be thought of before going on; nothing stands in the way.                                                                                                                                                                                            |
| `Box`                       | A part of a light panel is set apart, such as one of two actions that must not be taken for each other. `tinted` marks the one that matters more.                                                                                                                                        |
| `Hint`                      | A few small words help with what stands next to them, on a light surface. A field's own goes in `FormField`'s `hint`.                                                                                                                                                                    |
| `ConfirmDialog`             | A question has to be answered before anything else. Render it to open it; `confirmLabel` names the action ("Delete group"), and Escape cancels.                                                                                                                                          |
| `ConfirmDialog destructive` | Going ahead cannot be undone: the button is the danger one.                                                                                                                                                                                                                              |
| `ConfirmDialog informOnly`  | There turns out to be nothing to decide, only something to tell, where a question was expected: one button, no Cancel.                                                                                                                                                                   |
| `Dialog`                    | One thing is read closer, over the page, such as the details of an event. `title` and the close button stay in view; what can be done with it goes last. It fills the width of a phone and scrolls. Render it to open it; Escape and the button call `onClose`, and the focus goes back. |

## Links and marks

Each takes `on="light"` (default) or `on="dark"`, the surface it is on, as
`Eyebrow` does. On `dark` the tones are the same roles, lightened or darkened
as far as the hero asks, so that each is readable on its tint over the hero.

| Component                           | Use when                                                                                                                             |
| ----------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------ |
| `ArrowLink`                         | A link stands on its own and leads on, such as to all of a list of which a few are shown. A link within a sentence is a plain `<a>`. |
| `Badge tone="neutral"` (default)    | A plain fact is marked, such as a group someone is in.                                                                               |
| `Badge tone="primary"`              | It goes with the main action, such as who may administer.                                                                            |
| `Badge tone="secondary"`            | A second kind of mark has to be told from the first.                                                                                 |
| `Badge tone="accent"`               | Something should be noticed, such as something new.                                                                                  |
| `Badge tone="danger"`               | Something is wrong or cannot be used, such as a disabled account.                                                                    |
| `IconChip tone="primary"` (default) | An icon marks what a panel or a row is about.                                                                                        |
| `IconChip tone="secondary"`         | A second kind of thing stands beside the first; keep one tone for one kind.                                                          |
| `IconChip tone="accent"`            | A kind of thing should be noticed above the others.                                                                                  |

The icons of a `SectionTitle`'s chip that a tile's pages use are the kit's
too, such as `Archive` (drawn with `size={20}`): [`src/icons.ts`](src/icons.ts)
lists them. A tile may import no icon library, so one it lacks is added there.
Keep one icon to one kind of part.

Under the pointer an `ArrowLink` is tinted and its arrow slides, and an
`IconChip` in a link or button fills with the accent.

A `Badge` stays on one line, so keep it to a word or two. It is not a button.
An `IconChip` and its icon say nothing to a screen reader, so put the words
beside it.

## Numbers

| Component | Use when                                                                                                                                                                                                                                |
| --------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `Figures` | What happened or what there is comes down to a few counts that are read side by side, such as what a sync added and deleted. `on="light"` (default) or `on="dark"`, where each count stands on glass, such as in `PageLayout`'s `foot`. |

## Dates, numbers and names

A page writes and compares through these, so that they follow the chosen
language: English is British, and Swedish sorts Å, Ä and Ö last. `just lint`
refuses `Intl`, `toLocaleString` and its relatives, and `localeCompare`
anywhere else.

| Export         | Use when                                                                                                           |
| -------------- | ------------------------------------------------------------------------------------------------------------------ |
| `dateFormat`   | A date or a time is written: `dateFormat({ day: "numeric", month: "short" }).format(date)`, with `Intl`'s options. |
| `dayAndTime`   | A day and a time written apart stand as one: `dayAndTime(day, time, ", ")`; Swedish has `kl.` between them.        |
| `inWords`      | The same for a day as a string, such as `2027-08-16`, which no timezone moves.                                     |
| `formatNumber` | A number is written. `Figures` does it itself.                                                                     |
| `compareNames` | Names or titles are sorted; 2 comes before 10.                                                                     |
| `capitalised`  | A day or a month stands as a heading: Swedish writes them in lower case.                                           |
| `isoDay`       | The day it is in a timezone is wanted as `2027-08-16`, in every language.                                          |

## Tile pages

| Export          | Use when                                                                                    |
| --------------- | ------------------------------------------------------------------------------------------- |
| `TilePages`     | A type: a tile's frontend lists its pages, each under the route its backend declares.       |
| `TilePageProps` | A type: a page takes what the shell gives it (`moduleId`, `tileId`, `params` and `client`). |

## What lint refuses

A page lays kit parts out; its look is theirs. `just lint` refuses these in
`frontend/ui` and `tiles/*/frontend`, in a class or in a style
([ADR 0019](../../docs/adr/0019-colour-roles-and-form-language.md)):

| Refused                 | Such as                                                                                          |
| ----------------------- | ------------------------------------------------------------------------------------------------ |
| A radius                | `rounded`, `rounded-*`, `borderRadius`                                                           |
| A shadow                | `shadow-*`, `inset-shadow-*`, `drop-shadow-*`, `boxShadow`                                       |
| A font family           | `font-sans`, `font-mono`, `font-display`, `font-hand`, `font-wordmark`, `font-[…]`, `fontFamily` |
| A type size             | `text-xs` to `text-9xl`, `text-[13px]`, `leading-*`, `tracking-*`                                |
| An arbitrary space/size | `p-[…]`, `gap-[…]`, `w-[…]`, `min-h-[…]`, `inset-[…]` and the like                               |
| Effects and motion      | `backdrop-*`, `blur-*`, `bg-linear-*`, `transition`, `duration-*`, `animate-*`, hover moves      |

Layout stays yours: `flex`, `grid` (arbitrary tracks too), `gap-*`, `p-*` and
`m-*` on the spacing scale, `w-full`, `max-w-md`, breakpoints, `sr-only`, text
alignment and wrapping, font weights and the theme's colours. A look you miss
is added to the kit, with its entry here. The files that define the theme and
test files are not checked.

## Colours

The theme's role colours, and what is derived from them, are the only colours
a page uses. An admin chooses the roles, so write no hex value, no
`rgb()` or `oklch()`, and no colour of Tailwind's own palette (`gray-500`,
`white` and the like), in a class or in a style. `just lint` refuses such a
colour in `frontend/ui` and `tiles/*/frontend`
([ADR 0019](../../docs/adr/0019-colour-roles-and-form-language.md) §5); the
files that define the theme itself are excepted.

Each name works with `bg-`, `text-`, `border-`, `ring-` and `outline-`, as in
`bg-page`, `text-secondary-ink`, `text-muted` and `border-border`, and can be
thinned as in `bg-danger/10`.

| Name                                                                       | Use when                                                                           |
| -------------------------------------------------------------------------- | ---------------------------------------------------------------------------------- |
| `page`                                                                     | The light background of a page.                                                    |
| `surface`                                                                  | A card, a form or a box on the page.                                               |
| `text`                                                                     | Ordinary text on a light surface.                                                  |
| `muted`                                                                    | Text that helps and is not the matter itself, on a light surface.                  |
| `border`                                                                   | Lines and edges on a light surface.                                                |
| `field`                                                                    | The edge of a box to write or choose in.                                           |
| `read-only`                                                                | The fill of a box that is read only.                                               |
| `danger`                                                                   | Something is wrong or cannot be undone.                                            |
| `hero`                                                                     | The dark surface.                                                                  |
| `on-hero`                                                                  | Text on `hero`.                                                                    |
| `primary`                                                                  | A fill or a line in the main colour.                                               |
| `secondary`                                                                | A fill or a line for a second highlight.                                           |
| `accent`                                                                   | What stands out on the dark surface; too weak as text on light ones.               |
| `on-primary`, `on-secondary`, `on-accent`                                  | Text on a fill of that role.                                                       |
| `primary-ink`, `secondary-ink`, `accent-ink`                               | Coloured text on a light surface.                                                  |
| `primary-on-dark`, `secondary-on-dark`, `accent-on-dark`, `danger-on-dark` | Coloured text on the hero, or on a tint of the same name over it, at most `/14`.   |
| `primary-tint`, `secondary-tint`, `accent-tint`                            | A faint fill under what is marked or under the pointer, with the role's ink on it. |
| `primary-hover`, `secondary-hover`, `accent-hover`                         | A filled part of that role under the pointer.                                      |
| `hero-glow`, `accent-glow`                                                 | A glow or a shadow; never under text that depends on it.                           |

The glass of a tile and the second glow have colours of their own, derived from
the roles like the rest:

| Name               | Use when                                                         |
| ------------------ | ---------------------------------------------------------------- |
| `glass-line`       | The edge of a surface of glass.                                  |
| `glass-line-hover` | That edge under the pointer.                                     |
| `glow-2`           | The second glow of the panel, at the foot left, under the glass. |

`transparent` and `current` are fine too.

The fonts are the theme's too, and the kit's parts bring them: a page sets
none. `font-hand` is for "by" in the footer and `font-wordmark` for "skáli" there, and
nothing else.

## Type, radius and elevation

The form of the pages, from [`src/tokens.css`](src/tokens.css). The kit's parts
bring it with them; these are for building a part. Spacing has no tokens: use
Tailwind's own scale.

A size brings its line height and letter spacing. Weight and font are set next
to it.

| Type size            | Use when                                                        |
| -------------------- | --------------------------------------------------------------- |
| `text-welcome`       | The heading that welcomes someone to the panel. There is one.   |
| `text-page-title`    | The title of a page, on the band.                               |
| `text-figure`        | A count that is read at a glance.                               |
| `text-brand`         | The organization's name beside its logo, in the top bar.        |
| `text-section-title` | The heading of a part of a page.                                |
| `text-row-lead`      | The time or the like that leads a row of a list.                |
| `text-tile-title`    | The name on a tile, a section label, or the line under a title. |
| `text-detail`        | A few lines that describe something named above them.           |
| `text-badge`         | A mark of a word or two.                                        |
| `text-hand`          | The handwritten word in the footer.                             |
| `text-wordmark`      | skáli's own name in the footer.                                 |

Ordinary text is `text-base`, a hint or a tile's status `text-sm`, and the line
under the welcome heading `text-lg`.

| Radius           | Use when                                      |
| ---------------- | --------------------------------------------- |
| `rounded-panel`  | A panel.                                      |
| `rounded-tile`   | A tile.                                       |
| `rounded-figure` | A count on a piece of glass of its own.       |
| `rounded-box`    | A box within a page: a message, an icon chip. |
| `rounded-field`  | A field that is typed or chosen in.           |

A button and a badge are `rounded-full`.

| Elevation           | Use when                                                           |
| ------------------- | ------------------------------------------------------------------ |
| `glass`             | Something on the dark surface can be used, or shows a count.       |
| `glass-hover`       | Glass is under the pointer: `link-hover:glass-hover`.              |
| `shadow-tile`       | A tile can be opened.                                              |
| `shadow-tile-hover` | That tile is under the pointer: `link-hover:shadow-tile-hover`.    |
| `shadow-figure`     | A count stands on a piece of glass.                                |
| `shadow-panel`      | A panel stands on a light page; it draws the panel's edge as well. |

What cannot be used, such as a tile someone is not let into, lies flat: no
glass and no shadow. Depth says what can be used.

## Motion

The kit's parts answer the pointer by themselves, and only the kit moves: a
page writes no transition of its own (see "What lint refuses"). A part that can
be clicked uses the same tokens, from [`src/motion.css`](src/motion.css):

| Token               | Use when                                                                                     |
| ------------------- | -------------------------------------------------------------------------------------------- |
| `--motion-duration` | Any transition: `duration-(--motion-duration)`.                                              |
| `--motion-ease`     | Any transition: `ease-(--motion-ease)`.                                                      |
| `--motion-lift`     | Something that can be clicked lifts under the pointer: `hover:-translate-y-(--motion-lift)`. |

In the kit, put movement under `motion-safe:`; a change of colour happens
either way.

Use `hover:` for an element's own hover, and `link-hover:` for the hover of the
link or button around it. Both answer only a pointer that can hover, and not a
finger. There is no decorative motion.
