// What every form control of the kit has in common: the focus ring, the border
// that answers the pointer and the look of an invalid value.

// The ring takes the colour of the surface the control is on
export const focusRing =
  "focus-visible:outline-3 focus-visible:outline-offset-2 focus-visible:outline-[var(--focus-color,var(--theme-primary))]";

// Neither hover, on a disabled or an invalid control: the error stays in sight
export const hoverBorder =
  "not-disabled:not-aria-disabled:not-aria-invalid:not-user-invalid:not-[[readonly]]:hover:border-primary";

export const invalidBorder = "aria-invalid:border-danger user-invalid:border-danger";

export const controlMotion = "transition-colors duration-(--motion-duration) ease-(--motion-ease)";

/** A box to write or choose in, a finger high; a `<select>` too, which is lower by itself. */
export const fieldClass = [
  "min-h-11 min-w-0 rounded-field border border-field bg-surface px-3 py-2 text-base text-text",
  "disabled:opacity-60 aria-disabled:opacity-60",
  // Read only: grey, its value still to be selected. By the
  // attribute, as `:read-only` is every `<select>` too
  "[&[readonly]]:border-border [&[readonly]]:bg-read-only [&[readonly]]:text-muted",
  // A `<select>` knows no `readonly`: disabled, it is how a choice is only read
  "[&:is(select):disabled]:bg-read-only",
  controlMotion,
  focusRing,
  hoverBorder,
  invalidBorder,
  // A second line of the danger colour, which a border colour alone is too little for
  "aria-invalid:ring-1 aria-invalid:ring-danger user-invalid:ring-1 user-invalid:ring-danger",
].join(" ");
