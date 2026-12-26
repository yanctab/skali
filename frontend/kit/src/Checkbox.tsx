import type { ComponentProps, ReactNode } from "react";
import { controlMotion, focusRing, hoverBorder, invalidBorder } from "./control";
import { useField } from "./FormField";

type CheckboxProps = Omit<ComponentProps<"input">, "type" | "className"> & {
  /** What ticking it means. A click on it ticks the box. */
  label: ReactNode;
};

// `muted` and not `border`: the edge of an empty box is all there is to see of it
const box = [
  "peer m-0 cursor-pointer appearance-none border-2 border-muted checked:border-primary checked:bg-primary",
  "disabled:cursor-default disabled:opacity-60 aria-disabled:cursor-default aria-disabled:opacity-50",
  controlMotion,
  focusRing,
  hoverBorder,
  // Ticked, the border is primary already, so the hover goes a shade further
  "not-disabled:not-aria-disabled:not-aria-invalid:not-user-invalid:checked:hover:border-primary-hover",
  invalidBorder,
].join(" ");

// The whole row is the target, a finger high
const row = "flex min-h-11 items-center gap-2.5 font-medium";

/** A yes or no that is one of several, or that is sent with its form. */
export function Checkbox({ label, ...props }: CheckboxProps) {
  const field = useField();
  return (
    <label className={row}>
      <span className="relative flex size-5 shrink-0">
        {/* Forced colours take the fill away, so the browser draws the box there */}
        <input
          {...field}
          {...props}
          type="checkbox"
          className={`size-5 rounded-sm bg-surface forced-colors:appearance-auto ${box}`}
        />
        <svg
          aria-hidden
          viewBox="0 0 20 20"
          className="pointer-events-none invisible absolute inset-0 text-on-primary peer-checked:visible forced-colors:hidden"
        >
          <path d="M5 10.5l3.5 3.5L15 7" fill="none" stroke="currentColor" strokeWidth="2.5" />
        </svg>
      </span>
      <span className="min-w-0 wrap-anywhere">{label}</span>
    </label>
  );
}

/** A yes or no that takes effect as soon as it is changed. */
export function Switch({ label, ...props }: CheckboxProps) {
  const field = useField();
  return (
    <label className={row}>
      <span className="relative flex h-6 w-11 shrink-0">
        <input
          {...field}
          {...props}
          type="checkbox"
          role="switch"
          className={`h-6 w-11 rounded-full bg-muted ${box}`}
        />
        <span
          aria-hidden
          className="pointer-events-none absolute top-1 left-1 size-4 rounded-full bg-surface peer-checked:translate-x-5 peer-checked:bg-on-primary motion-safe:transition-[translate] motion-safe:duration-(--motion-duration) motion-safe:ease-(--motion-ease) forced-colors:bg-[CanvasText]"
        />
      </span>
      <span className="min-w-0 wrap-anywhere">{label}</span>
    </label>
  );
}
