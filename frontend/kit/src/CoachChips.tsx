import { X } from "lucide-react";
import { useEffect, useId, useRef, useState, type KeyboardEvent } from "react";
import { matching } from "./MultiSelect";
import { onOutsidePress } from "./outsidePress";
import { kitTexts } from "./texts";
import { TextInput } from "./TextInput";

interface CoachChipsProps {
  /** What is picked, such as a plural noun; it stands over the field. */
  label: string;
  /** The names there are to pick from, each once. */
  options: string[];
  picked: string[];
  onPick: (picked: string[]) => void;
}

/** What can still be picked and has `typed` in it, ignoring case. */
export const suggested = (options: string[], picked: string[], typed: string) =>
  matching(options, typed).filter((name) => !picked.includes(name));

/**
 * A few people picked from many by typing a name. Each pick stands as a chip
 * that a tap removes. The names that fit are listed while the field is in use,
 * and it stays so after a pick, for the next one; Enter picks the first. Escape
 * closes the list. It has its own `label`: don't put it in a `FormField`.
 */
export function CoachChips({ label, options, picked, onPick }: CoachChipsProps) {
  const id = useId();
  const root = useRef<HTMLDivElement>(null);
  const [typed, setTyped] = useState("");
  const [open, setOpen] = useState(false);
  const found = suggested(options, picked, typed);
  const field = () => root.current!.querySelector("input")!;

  useEffect(() => {
    if (!open) return;
    function onKey(event: globalThis.KeyboardEvent) {
      if (event.key !== "Escape") return;
      // The list is on top: what is under it does not close as well
      event.stopPropagation();
      event.preventDefault();
      setOpen(false);
    }
    document.addEventListener("keydown", onKey, true);
    const unwatch = onOutsidePress(root.current!, () => setOpen(false));
    return () => {
      document.removeEventListener("keydown", onKey, true);
      unwatch();
    };
  }, [open]);

  /** What was tapped goes away with the tap: the focus goes back to the field. */
  function change(names: string[]) {
    onPick(names);
    setTyped("");
    // On a touch screen a focused field brings up a keyboard over the page
    if (!document.documentElement.hasAttribute("data-touch")) field().focus();
  }

  /** The arrows go between the field and the names, Enter picks the first. */
  function keys(event: KeyboardEvent) {
    if (event.key === "Enter" && event.target === field()) {
      event.preventDefault();
      if (open && found[0]) change([...picked, found[0]]);
      return;
    }
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (!step) return;
    event.preventDefault();
    setOpen(true);
    const stops = [field(), ...root.current!.querySelectorAll<HTMLElement>("[data-suggestion]")];
    const at = stops.indexOf(document.activeElement as HTMLElement);
    stops[Math.max(0, Math.min(stops.length - 1, at + step))]?.focus();
  }

  return (
    <div
      ref={root}
      className="flex w-full max-w-md flex-col gap-1.5"
      onBlur={({ relatedTarget }) => {
        if (relatedTarget && !root.current!.contains(relatedTarget)) setOpen(false);
      }}
    >
      <label htmlFor={id} className="font-[650]">
        {label}
      </label>
      <Chips
        picked={picked}
        onRemove={(name) => change(picked.filter((other) => other !== name))}
      />
      <div className="relative flex flex-col" onKeyDown={keys}>
        <TextInput
          id={id}
          type="search"
          placeholder={kitTexts.search}
          autoComplete="off"
          value={typed}
          onFocus={() => setOpen(true)}
          onClick={() => setOpen(true)}
          onChange={(event) => {
            setTyped(event.target.value);
            setOpen(true);
          }}
        />
        {open && (
          <div className="surface-light absolute inset-x-0 top-full z-10 mt-2 flex flex-col rounded-tile p-2 shadow-panel">
            <Suggestions found={found} onPick={(name) => change([...picked, name])} />
            {/* Always there, so that a screen reader is told when it gets its words */}
            <p role="status" className="px-2 text-muted empty:sr-only">
              {found.length === 0 && kitTexts.noMatch}
            </p>
          </div>
        )}
      </div>
    </div>
  );
}

/** The picks, each a button that removes it. */
export function Chips({
  picked,
  onRemove,
}: {
  picked: string[];
  onRemove: (name: string) => void;
}) {
  if (picked.length === 0) return null;
  return (
    <ul className="flex flex-wrap gap-2">
      {picked.map((name) => (
        <li key={name} className="max-w-full">
          <button
            type="button"
            aria-label={kitTexts.remove(name)}
            onClick={() => onRemove(name)}
            className="flex min-h-11 max-w-full cursor-pointer items-center gap-2 rounded-full bg-primary-tint py-1 pr-3 pl-4 text-left font-[650] wrap-anywhere text-primary-ink hover:bg-primary/20"
          >
            {name}
            <X aria-hidden size={16} className="shrink-0" />
          </button>
        </li>
      ))}
    </ul>
  );
}

/** The names that fit what is typed, each a button that picks it. */
export function Suggestions({
  found,
  onPick,
}: {
  found: string[];
  onPick: (name: string) => void;
}) {
  return (
    <ul className="max-h-[min(17rem,45dvh)] overflow-y-auto overscroll-contain">
      {found.map((name) => (
        <li key={name}>
          <button
            type="button"
            data-suggestion
            onClick={() => onPick(name)}
            className="min-h-11 w-full cursor-pointer rounded-field px-2 text-left wrap-anywhere hover:bg-primary-tint"
          >
            {name}
          </button>
        </li>
      ))}
    </ul>
  );
}
