// The admin's switch for the edit view of the panel. A button, not a checkbox:
// a browser may restore a checkbox's state on reload. It is drawn for the dark
// band of the page frame.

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
        className={`flex h-6 w-11 rounded-full p-0.5 ${on ? "justify-end bg-accent" : "bg-on-hero/30"}`}
      >
        <span className={`size-5 rounded-full ${on ? "bg-on-accent" : "bg-on-hero"}`} />
      </span>
    </button>
  );
}
