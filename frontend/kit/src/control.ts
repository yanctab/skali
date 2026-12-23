// What every form control of the kit has in common: the focus ring, the border
// that answers the pointer and the look of an invalid value.

// The ring takes the colour of the surface the control is on
export const focusRing =
  "focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--focus-color,var(--theme-primary))]";

// Neither hover, on a disabled or an invalid control: the error stays in sight
export const hoverBorder =
  "not-disabled:not-aria-disabled:not-aria-invalid:not-user-invalid:hover:border-primary";

export const invalidBorder = "aria-invalid:border-danger user-invalid:border-danger";

export const controlMotion = "transition-colors duration-(--motion-duration) ease-(--motion-ease)";

/** A box to write or choose in. */
export const fieldClass = [
  "min-w-0 rounded-md border border-border bg-surface px-3 py-2 text-text",
  // One line with its padding and border: a `<select>` is lower by itself
  "min-h-[calc(1.5em+--spacing(4)+2px)]",
  "disabled:opacity-60",
  controlMotion,
  focusRing,
  hoverBorder,
  invalidBorder,
  // A second line of the danger colour, which a border colour alone is too little for
  "aria-invalid:ring-1 aria-invalid:ring-danger user-invalid:ring-1 user-invalid:ring-danger",
].join(" ");
