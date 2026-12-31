# Designing a page in skali

The frontend-design skill is written for a page with a look of its own. A page
of skali shares one look with every other, so the skill's questions are partly
answered here.

## Grounding, the same for every page

- **Subject:** a small organization's own panel: its tiles, its settings and its
  tools.
- **Audience:** members, coaches, volunteers and office staff, often on a phone,
  rarely designers.
- **Job:** get to the thing and do it.

## The identity is settled

It is skali's, set by the kit, and the organization's, set by the five colours
its admin picks. A tile does not make its own: a page that looks different from
the others is a defect, however good it looks alone.

**Fixed:** colours, fonts, type scale, radius, elevation and motion. The kit's
parts bring them, and `just lint` refuses a page's own. Where the skill asks for
a plan of colour and type, or for aesthetic risk, this is the answer.

## Where a page is free

- **Layout**, made from kit parts.
- **Variants**, chosen by the catalogue's "use when" lines.
- **At most one memorable element**, taken from a kit part made for it, such as
  `Hero`, `KeyLines` or `Figures`. Most pages need none.
- **Copy**, by the skill's writing section: plain verbs, sentence case, errors
  that say what to do.

## The foot of a page

Every page ends with the logo and "by skáli", centred, which the panel
app adds. Decided by the developer (2026-12-30):

1. The footer has no bar, line or fill of its own. The top bar stays one surface
   with what is below it, and the look of neither is a choice on the Theme page.
2. "by" is written as if by hand, and "skáli" is larger, in wide heavy letters
   that contrast with it. Both fonts are used for nothing else. The name is spelt
   with its accent there, and the words are the same in every language.
3. It is not a link.
4. The logo is the organization's own. Without one it is skáli's: the gable of a
   hall, which is what the word means, with crossed beams.

## Kept out

Of the skill's generic tells, lint catches only some. Keep these out too:

- tracked capital labels: an `Eyebrow` is in sentence case;
- a grey shadow under every box: depth says what can be used;
- monospace data labels;
- arrow characters in link or button text: the arrow is an icon;
- gradient washes as decoration;
- numbered markers on what is not a sequence.

## Marks on an event

Three questions have three shapes, so that one event can answer all of them and
none is read as another:

| Question                    | Shape                                                                        | Part          |
| --------------------------- | ---------------------------------------------------------------------------- | ------------- |
| Is something wrong?         | A **filled** block with square corners and a word                            | `ClashMark`   |
| Where does a request stand? | An **outline**: a pill with icon and word, and the same line round the event | `RequestMark` |
| Whose is it?                | A **dot** beside the name                                                    | `ColourDot`   |

- A filled mark is only for what is wrong. A request state is never filled.
- Colour is never the only thing that tells: a mark has its word, and a team's
  colour stands beside its name.
- Where there is no room for words, as in a month on a phone, a mark is an icon
  of its own shape, and the words are in the name of the day.
- The team colours are sixteen: eight fixed hues, each in a lighter and a darker
  shade. They tell teams apart and mean nothing else.

### Decided by the developer (2026-12-29)

1. The marks keep their looks: Clash red, Tight orange (the accent), Same cup
   grey, No coach dark.
2. Team colours are fixed hues in `tokens.css` and do not follow the theme, so
   a team keeps its colour when the theme changes. Each is seen at 3:1 or more
   on the light surfaces and on the hero of every preset; a new preset is
   checked by the test of the team colours in `themeVars.test.ts`.
3. A marked event is drawn at least 90 minutes high in a day and a week, with
   one mark too.
4. Where a week's column is narrow, the request mark is its icon alone; its
   words are its tooltip (`title`) and its accessible name. Since 10, this
   holds wherever its words do not fit.
5. `DetailPane` wraps the content it stands beside, so its signature differs
   from the story's notes (see the [catalogue](README.md#looking-closer)).
6. The Swedish words of the marks are in `docs/swedish-terms.md`.
7. No showcase page: the parts are in the [catalogue](README.md).
8. `DetailPane` stands beside the content from 70rem, and is a sheet under it,
   as at 1024 px: there a pane beside would narrow a week until its grid became
   a list. From 70rem the content keeps the 42rem the grid needs.
9. When `DetailPane` closes, by its button, Escape or a tap outside, the focus
   goes back to the event (button or row) that opened it; a tap on something
   else leaves the focus there.
10. The request mark is its icon alone whenever its word does not fit, in any
    view, such as two events side by side in a wide week: it measures its room,
    not the view. It leaves out the new time first, and never breaks a word.
    Its words stay its tooltip (`title`) and its accessible name. (2026-12-29)
11. A colour dot stays with the text it belongs to: no line breaks between the
    dot and a team's name or an event's title, also in a long row at 375 px.
    (2026-12-29)
12. A week stays a list by day under 42rem, and 8 stands: beside the pane the
    content keeps the 42rem of the grid. Where the grid is narrow, a long word
    in an event breaks at a syllable with a hyphen (`hyphens: auto`), in the
    language of the page's `lang`, never inside a word without one. Only a word
    with no syllable the browser knows breaks where it would overflow.
    (2026-12-29) Hyphens are for every grid under 56rem, a day under 42rem
    included, and for none that is wider (#128, #148).
13. Three or more games at once in a week stay one button with their number,
    and it shows the marks of all of them: a clash in any one is a clash mark
    on the button. The day and the list write each of them out. (2026-12-29)
14. Games at the same time in a narrow day stand one under the other.
    (2026-12-29)
15. Under 42rem a week is a list by day, not a day at a time. (2026-12-29)
16. A month's chips write no kind, so that months stay compact; a week and a day
    write it on the event. (2026-12-30)
17. What is read in the pane or sheet is edited there: the form takes the place
    of the facts. Escape closes the form, not the pane, and the focus goes back
    to Edit. (2026-12-30) A tap outside or Close on a form with something typed
    asks before it discards it; the form's own Cancel and Escape discard at
    once. (#148)
18. Not final, a clash with a match that has no venue and so likely no final
    time, is a pale Tight: the accent's tint with its ink, as quiet as Same cup
    but not grey. (2026-12-30) Its tint hides what is under it, so that the
    word is read at 4.5:1 on a grey card too.

## A week and a day

A game is read whole: its time, its teams and its marks. Nothing in a calendar
is cut to fit.

- Under 42rem a week is a list by day, not seven columns. A list, and not one
  day at a time: the whole week is read by scrolling, with nothing to step
  through.
- The grid's hours give way to what is written in them, so an hour can be
  higher than another. The hour lines still say when.
- Events at the same time are one under the other, in a week and in a day under
  42rem: a column is too narrow to share. A wider day sets them side by side.
  Three or more in a week are a button with their number, which shows the
  marks of all of them; the day and the list write each one out.
- In a grid under 56rem, a day under 42rem included, a long word breaks at a
  syllable with a hyphen, in its language (the page's, unless a name is marked
  with its own), and never inside a word without one. A grid of 56rem or more
  hyphenates nothing.

## Looking closer

What is tapped is shown in a `DetailPane`: beside the content where the window
is 70rem or more, so that both are read at once, and as a sheet from the foot of
a narrower one. Closed, it gives the focus back to what opened it. A `Dialog` is for what has to be finished before going back.

## A look the kit lacks

It goes into the kit, with its entry in the [catalogue](README.md), and is never
made up on one page. The kit is skali's, so for a variant's tile this is a
change in the skali repo.
