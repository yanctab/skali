# ADR 0019: Colour roles and the kit's form language

- Status: Accepted
- Date: 2026-12-23
- Changes: ADR 0017 (§4), ADR 0014 (§3). See "Edits made in other documents" at the end.
- Revised: 2026-12-26 (§5: lint also refuses a tile's own radius, shadow, font family and
  arbitrary sizes and spacing, in `frontend/ui` too; §6: an agent reads `frontend/kit/DESIGN.md`
  after loading the frontend-design skill)

## Context

- The theme of ADR 0017 has three colours: hero, accent and primary. The page background and the
  other surfaces are fixed, so an organization's palette only reaches part of the panel.
- The kit's vocabulary is small: few button variants, no response under the pointer outside the
  panel's cards, and admin pages built from classes of their own instead of from the kit.
- A tile's pages are mostly written by coding agents, and get their look only from the kit
  (ADR 0014 §3). With so little to choose from, every page looks the same, and the way to vary
  one is a raw colour, which skips the theme.

## Decision

### 1. An admin picks five colour roles

| Role | What it colours |
|---|---|
| `hero` | the dark surface, such as the menu bar |
| `primary` | the main colour of actions and links |
| `accent` | what stands out on the dark surface |
| `secondary` | a second highlight, for variation |
| `page` | the light background of admin and form pages |

- `secondary` and `page` are new. A role with nothing stored has skali's default. A preset sets
  all five.
- Everything else is **derived** from the five roles and skali's fixed text colour, and is not
  configurable:
  - the **on-colour** of `hero`, `primary`, `accent` and `secondary`: the light or the dark text,
    whichever has more contrast;
  - the **ink shades** of `primary`, `secondary` and `accent`: the role darkened until it reaches
    4.5:1 on `page`, for coloured text on light pages;
  - the **surface** of cards and forms on the page, the **borders** and the **muted text**, from
    `page` and the text colour;
  - the **glows** and **hover tints**. These carry no text of their own and are not checked for
    contrast.
- The derivation is done in the frontend, the same way for the stored theme and for a choice that
  is not saved yet.
- The text colour and the danger colour stay fixed.

### 2. The server checks what has to be readable

- **`hero`, `primary`, `accent` and `secondary` must each reach 4.5:1** (WCAG AA) with white or
  with the dark text.
- **`accent` must also reach 4.5:1 on `hero`**, since it is text there, such as the label over a
  title. A change of either is checked against the other as stored, or as skali's default. The
  glow on the hero lightens it, so a narrow screen, with text all the way across, has the glow
  above the text.
- **`page` must reach 4.5:1 against the fixed text colour `#1c2430`.** There are no dark pages.
- A change that does not is refused with the reason, as in ADR 0017 §4.
- A bright colour that is too weak as text on the page is still accepted as a role: coloured text
  uses its ink shade.

### 3. Motion is fixed

- The effects are skali's **form language**, not a setting. One set of motion tokens, a short
  duration with an ease-out curve and a small lift, is used by every interactive part of the kit.
- What can be clicked responds to the pointer: it lifts, shifts tint or slides its arrow.
- **Movement only under `prefers-reduced-motion: no-preference`.** Colour changes happen either
  way.
- **Hover effects only under `(hover: hover)`**, so that what was tapped on a touch screen does not
  stay lifted.
- There is no decorative motion.

### 4. The kit catalogue is the design vocabulary for pages

- `frontend/kit/README.md` is the **catalogue**: every component and variant of `@skali/kit`, each
  with a line on when to use it.
- Whoever designs a page, a tile's or the panel app's, chooses from the catalogue. A look it lacks
  is added to the kit, with its entry in the catalogue.
- The panel app's own pages are built from the kit too.
- The "use when" lines are recommendations. The design decision belongs to whoever designs the
  page.

### 5. Lint refuses hard-coded colours

- `just lint` **refuses a hard-coded colour in `tiles/*/frontend` and in `frontend/ui`**: an
  arbitrary colour value in a class, a colour in an inline style, and a colour of Tailwind's own
  palette. The theme's role colours and what is derived from them are allowed.
- The files of `frontend/ui` that define the theme itself, its defaults, presets and derivation,
  are where colour values are written, and are excepted.

### 6. Frontend work loads the frontend-design skill

- A change to `frontend/` or `tiles/*/frontend` made by a coding agent loads the
  **frontend-design skill** first, and keeps to the kit catalogue.

## Consequences

- Positive: more of an organization's palette shows, on the panel and on the pages, from five
  choices.
- Positive: a tile page follows the theme, and an agent has something to vary it with.
- Positive: the readable combinations are kept by the checks and the derived shades, not by the
  admin's care.
- Negative: the kit is larger, and its catalogue has to be kept true.
- Negative: an admin cannot change an effect, or the colour of a single element.
- Negative: a page that needs a look the kit lacks needs a change to the kit first, which for a
  variant repo is a change in skali.
- Negative: the lint rule reads source text, and can only refuse the forms of colour it knows.

## Edits made in other documents (2026-12-23)

- `vision.md`: the admin picks the theme's five colour roles; pages are designed from the kit
  catalogue.
- `README.md`: the five colour roles and the kit catalogue.
- ADR 0014: a revision line; §3 the kit catalogue is the design vocabulary, and lint refuses
  hard-coded colours.
- ADR 0017: a revision line; §4 the five colour roles and their checks.
