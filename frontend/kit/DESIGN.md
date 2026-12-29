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
   words are its tooltip (`title`) and its accessible name.
5. `DetailPane` wraps the content it stands beside, so its signature differs
   from the story's notes (see the [catalogue](README.md#looking-closer)).
6. The Swedish words of the marks are in `docs/swedish-terms.md`.
7. No showcase page: the parts are in the [catalogue](README.md).

## Looking closer

What is tapped is shown in a `DetailPane`: beside the content where the window
is wide, so that both are read at once, and as a sheet from the foot of a narrow
one. A `Dialog` is for what has to be finished before going back.

## A look the kit lacks

It goes into the kit, with its entry in the [catalogue](README.md), and is never
made up on one page. The kit is skali's, so for a variant's tile this is a
change in the skali repo.
