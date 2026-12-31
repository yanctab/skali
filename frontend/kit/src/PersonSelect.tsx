import { useEffect, useId, useRef, useState, type KeyboardEvent, type Ref } from "react";
import { onOutsidePress } from "./outsidePress";
import { kitTexts } from "./texts";
import { TextInput } from "./TextInput";

/** One who can be picked. */
export interface Person {
  id: number;
  name: string;
  /** What tells them from another of the name. */
  detail: string;
}

interface PersonSelectProps {
  /** What is picked, such as a role; it stands over the field. */
  label: string;
  /** Those there are to pick from, in the order they are listed. */
  people: Person[];
  /** What stands in the field: the name of the one picked, or what was typed. */
  value: string;
  /** The id of the one picked; null while the field holds only what was typed. */
  picked: number | null;
  /** A letter was typed, with nobody picked, or somebody was picked. */
  onChange: (value: string, picked: number | null) => void;
  hint?: string;
  error?: string;
  /** The input's `name`, by which a form can find it. */
  name?: string;
  autoFocus?: boolean;
  ref?: Ref<HTMLInputElement>;
}

const plain = (name: string) => name.trim().split(/\s+/).join(" ").toLocaleLowerCase();

/** Who has `typed` in their name, ignoring case and extra spaces. */
export const fitting = <T extends Person>(people: T[], typed: string): T[] => {
  const sought = plain(typed);
  return people.filter((person) => plain(person.name).includes(sought));
};

/**
 * One person picked from many by typing a name: the single-choice sibling of
 * `MultiSelect`. The list opens on a press, on typing and on the down arrow,
 * narrows to the names that fit, and says of each what tells them apart. Enter
 * picks the first of what was typed, the arrows move in the list and Escape
 * closes it. Under the field stands what tells the picked one apart. A name
 * that nobody has stays in the field, with nobody picked. It has its own
 * `label`, `hint` and `error`: don't put it in a `FormField`.
 */
export function PersonSelect(props: PersonSelectProps) {
  const { label, people, value, picked, onChange, hint, error, name, autoFocus, ref } = props;
  const id = useId();
  const root = useRef<HTMLDivElement>(null);
  const [open, setOpen] = useState(false);
  // With one picked the field holds their name, which narrows nothing
  const found = picked === null ? fitting(people, value) : people;
  const one = people.find((person) => person.id === picked);
  const field = () => root.current!.querySelector("input")!;

  useEffect(() => {
    if (!open) return;
    function onKey(event: globalThis.KeyboardEvent) {
      if (event.key !== "Escape") return;
      // The list is on top: what is under it does not close as well. And a
      // search field would only empty itself
      event.stopPropagation();
      event.preventDefault();
      field().focus();
      setOpen(false);
    }
    document.addEventListener("keydown", onKey, true);
    const unwatch = onOutsidePress(root.current!, () => setOpen(false));
    return () => {
      document.removeEventListener("keydown", onKey, true);
      unwatch();
    };
  }, [open]);

  function pick(person: Person) {
    onChange(person.name, person.id);
    setOpen(false);
    // On a touch screen a focused field brings up a keyboard over the page
    if (!document.documentElement.hasAttribute("data-touch")) field().focus();
  }

  /** The arrows go between the field and the list, Enter picks the first. */
  function keys(event: KeyboardEvent) {
    if (event.key === "Enter" && event.target === field()) {
      // With nothing to pick, Enter sends the form as in any field
      if (open && picked === null && value.trim() && found[0]) {
        event.preventDefault();
        pick(found[0]);
      }
      return;
    }
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (!step) return;
    event.preventDefault();
    setOpen(true);
    const stops = [field(), ...root.current!.querySelectorAll<HTMLElement>("[data-person]")];
    const at = stops.indexOf(document.activeElement as HTMLElement);
    stops[Math.max(0, Math.min(stops.length - 1, at + step))]?.focus();
  }

  const described = [one && `${id}one`, hint && `${id}hint`, error && `${id}error`]
    .filter(Boolean)
    .join(" ");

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
      <div className="relative flex flex-col" onKeyDown={keys}>
        <TextInput
          ref={ref}
          id={id}
          name={name}
          type="search"
          autoFocus={autoFocus}
          autoComplete="off"
          aria-expanded={open}
          aria-invalid={error ? true : undefined}
          aria-describedby={described || undefined}
          value={value}
          onClick={() => setOpen(true)}
          onChange={(event) => {
            onChange(event.target.value, null);
            setOpen(true);
          }}
        />
        {open && (
          <div className="surface-light absolute inset-x-0 top-full z-10 mt-2 flex flex-col rounded-tile p-2 shadow-panel">
            <People found={found} onPick={pick} />
            {/* Always there, so that a screen reader is told when it gets its words */}
            <p role="status" className="px-2 text-muted empty:sr-only">
              {found.length === 0 && kitTexts.noMatch}
            </p>
          </div>
        )}
      </div>
      {one && (
        <p id={`${id}one`} className="text-sm font-semibold text-primary-ink">
          {one.detail}
        </p>
      )}
      {hint && (
        <p id={`${id}hint`} className="text-sm text-muted">
          {hint}
        </p>
      )}
      {error && (
        <p id={`${id}error`} className="text-sm font-semibold text-danger">
          {error}
        </p>
      )}
    </div>
  );
}

/** The names that fit what is typed, each a button that picks it. */
export function People({ found, onPick }: { found: Person[]; onPick: (person: Person) => void }) {
  return (
    <ul className="max-h-[min(17rem,45dvh)] overflow-y-auto overscroll-contain">
      {found.map((person) => (
        <li key={person.id}>
          <button
            type="button"
            data-person
            onClick={() => onPick(person)}
            className="flex min-h-11 w-full cursor-pointer flex-col justify-center rounded-field px-2 py-1 text-left wrap-anywhere hover:bg-primary-tint"
          >
            <span className="font-[650]">{person.name}</span>
            <span className="text-sm text-muted">{person.detail}</span>
          </button>
        </li>
      ))}
    </ul>
  );
}
