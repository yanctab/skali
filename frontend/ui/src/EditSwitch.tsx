// The admin's switch for the edit view of the panel. A button, not a checkbox:
// a browser may restore a checkbox's state on reload.

interface EditSwitchProps {
  on: boolean;
  onChange: (on: boolean) => void;
}

export function EditSwitch({ on, onChange }: EditSwitchProps) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={on}
      onClick={() => onChange(!on)}
      className="flex cursor-pointer items-center gap-2 font-semibold"
    >
      Edit
      <span
        aria-hidden
        className={`flex h-6 w-11 rounded-full p-0.5 ${on ? "justify-end bg-primary" : "bg-text/25"}`}
      >
        <span className="size-5 rounded-full bg-surface" />
      </span>
    </button>
  );
}
