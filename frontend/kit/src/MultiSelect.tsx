import { ChevronDown } from "lucide-react";
import { useId } from "react";
import { fieldClass } from "./control";

interface MultiSelectProps {
  /** What is picked, such as a plural noun; it stands over the control. */
  label: string;
  /** What the closed control says while nothing is picked. */
  empty: string;
  /** What there is to pick from, in the order it is listed. */
  options: string[];
  picked: string[];
  onPick: (picked: string[]) => void;
}

/** The picked ones on the control's one line; a long name is cut off. */
function Picked({ empty, names }: { empty: string; names: string[] }) {
  const [first, second] = names;
  if (first === undefined) return <span className="truncate">{empty}</span>;
  if (names.length === 1) return <span className="truncate">{first}</span>;
  if (names.length === 2) {
    return (
      <>
        <span className="min-w-0 truncate">{first},</span>
        <span className="min-w-0 truncate">{second}</span>
      </>
    );
  }
  // How many more is never cut off
  return (
    <>
      <span className="min-w-0 truncate">{first}</span>
      <span className="shrink-0">and {names.length - 1} more</span>
    </>
  );
}

/**
 * Several chosen from a long list. Closed, it is one line that says what is
 * picked. It has its own `label`: don't put it in a `FormField`.
 */
export function MultiSelect({ label, empty, options, picked }: MultiSelectProps) {
  const id = useId();
  // What is picked and no longer offered is still said, and can be taken away
  const all = [...options, ...picked.filter((name) => !options.includes(name))];
  const names = all.filter((name) => picked.includes(name));

  return (
    <div className="flex w-full max-w-md flex-col gap-1.5">
      <span id={`${id}label`} className="font-[650]">
        {label}
      </span>
      <button
        type="button"
        aria-labelledby={`${id}label ${id}picked`}
        // The line names few; a screen reader is told them all
        aria-describedby={names.length > 2 ? `${id}all` : undefined}
        className={`flex w-full cursor-pointer items-center gap-2 text-left ${fieldClass}`}
      >
        <span id={`${id}picked`} className="flex min-w-0 flex-1 gap-1.5">
          <Picked empty={empty} names={names} />
        </span>
        <ChevronDown aria-hidden size={18} className="shrink-0" />
      </button>
      {names.length > 2 && (
        <span id={`${id}all`} hidden>
          {names.join(", ")}
        </span>
      )}
    </div>
  );
}
