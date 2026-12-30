import { ChevronDown } from "lucide-react";
import { useEffect, useId, useRef, useState, type KeyboardEvent } from "react";
import { Button } from "./Button";
import { Checkbox } from "./Checkbox";
import { ColourDot, type TeamColour } from "./ColourDot";
import { fieldClass } from "./control";
import { onOutsidePress } from "./outsidePress";
import { kitTexts } from "./texts";
import { TextInput } from "./TextInput";

interface MultiSelectProps {
  /** What is picked, such as a plural noun; it stands over the control. */
  label: string;
  /** What the closed control says while nothing is picked. */
  empty: string;
  /** What there is to pick from, in the order it is listed. */
  options: string[];
  picked: string[];
  onPick: (picked: string[]) => void;
  /** Each option's team colour, where it has one: a dot beside its name. */
  colours?: Partial<Record<string, TeamColour>>;
}

/** What has `typed` in it, ignoring case. */
export function matching(options: string[], typed: string): string[] {
  const sought = typed.trim().toLocaleLowerCase();
  return options.filter((option) => option.toLocaleLowerCase().includes(sought));
}

type PickedProps = Pick<MultiSelectProps, "empty" | "colours"> & { names: string[] };

/** The picked ones on the control's one line; a long name is cut off. */
function Picked({ empty, names, colours }: PickedProps) {
  const [first, second] = names;
  if (first === undefined) return <span className="truncate">{empty}</span>;
  /** A name with its dot before it; `after` is what parts it from the next. */
  const shown = (name: string, after = "") => {
    const colour = colours?.[name];
    if (!colour) return <span className="min-w-0 truncate">{name + after}</span>;
    return (
      <span className="flex min-w-0 items-center gap-1.5">
        <ColourDot colour={colour} />
        <span className="min-w-0 truncate">{name + after}</span>
      </span>
    );
  };
  if (names.length === 1) return shown(first);
  if (names.length === 2) {
    return (
      <>
        {shown(first, ",")}
        {shown(second!)}
      </>
    );
  }
  // How many more is never cut off
  return (
    <>
      {shown(first)}
      <span className="shrink-0">{kitTexts.andMore(names.length - 1)}</span>
    </>
  );
}

/**
 * Several chosen from a long list. Closed, it is one line that says what is
 * picked. Open, it is a list with a box for each, under a field that narrows it.
 * It stays open while several are picked; Escape closes it, as does a press
 * elsewhere on the page or the focus leaving it. It has its own `label`: don't
 * put it in a `FormField`.
 */
export function MultiSelect(props: MultiSelectProps) {
  const { label, empty, options, picked, onPick, colours } = props;
  const id = useId();
  const root = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const [open, setOpen] = useState(false);
  // What is picked and no longer offered is still said, and can be taken away
  const all = [...options, ...picked.filter((name) => !options.includes(name))];
  const names = all.filter((name) => picked.includes(name));

  useEffect(() => {
    if (!open) return;
    function onKey(event: globalThis.KeyboardEvent) {
      if (event.key !== "Escape") return;
      // The list is on top: what is under it does not close as well. And a
      // search field would only empty itself
      event.stopPropagation();
      event.preventDefault();
      setOpen(false);
      button.current?.focus();
    }
    document.addEventListener("keydown", onKey, true);
    // The focus stays where the press puts it
    const unwatch = onOutsidePress(root.current!, () => setOpen(false));
    return () => {
      document.removeEventListener("keydown", onKey, true);
      unwatch();
    };
  }, [open]);

  return (
    <div
      ref={root}
      className="relative flex w-full max-w-md flex-col gap-1.5"
      onBlur={({ relatedTarget }) => {
        // Some browsers give a tapped box the focus of nothing, which closes nothing
        if (relatedTarget && !root.current!.contains(relatedTarget)) setOpen(false);
      }}
    >
      <span id={`${id}label`} className="font-[650]">
        {label}
      </span>
      <button
        ref={button}
        type="button"
        aria-haspopup="dialog"
        aria-expanded={open}
        aria-controls={open ? `${id}box` : undefined}
        aria-labelledby={`${id}label ${id}picked`}
        // The line names few; a screen reader is told them all
        aria-describedby={names.length > 2 ? `${id}all` : undefined}
        onClick={() => setOpen(!open)}
        className={`flex w-full cursor-pointer items-center gap-2 text-left ${fieldClass}`}
      >
        {/* A container has no width of its own: the names never widen what they stand in */}
        <span id={`${id}picked`} className="@container flex min-w-0 flex-1 gap-1.5">
          <Picked empty={empty} names={names} colours={colours} />
        </span>
        <ChevronDown aria-hidden size={18} className={`shrink-0 ${open ? "rotate-180" : ""}`} />
      </button>
      {names.length > 2 && (
        <span id={`${id}all`} hidden>
          {names.join(", ")}
        </span>
      )}
      {open && (
        <Box
          id={`${id}box`}
          labelId={`${id}label`}
          options={all}
          picked={picked}
          onPick={onPick}
          colours={colours}
        />
      )}
    </div>
  );
}

type BoxProps = Pick<MultiSelectProps, "options" | "picked" | "onPick" | "colours"> & {
  id: string;
  labelId: string;
};

/** A name in the open list, with its dot on its first line. */
function Option({ name, colour }: { name: string; colour?: TeamColour }) {
  if (!colour) return name;
  return (
    <span className="flex gap-1.5">
      <span className="flex h-lh shrink-0 items-center">
        <ColourDot colour={colour} />
      </span>
      <span className="min-w-0">{name}</span>
    </span>
  );
}

/** The open list. It is made anew each time, so what was typed is gone. */
function Box({ id, labelId, options, picked, onPick, colours }: BoxProps) {
  const box = useRef<HTMLDivElement>(null);
  const [typed, setTyped] = useState("");
  const found = matching(options, typed);

  useEffect(() => {
    // On a touch screen a focused field brings up a keyboard over the list
    const touch = document.documentElement.hasAttribute("data-touch");
    const first = touch ? box.current : box.current!.querySelector("input");
    first!.focus({ preventScroll: true });
    box.current!.scrollIntoView({ block: "nearest" });
  }, []);

  /** The arrows go between the field and the boxes; Tab does as ever. */
  function move(event: KeyboardEvent) {
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (!step) return;
    event.preventDefault();
    const inputs = [...box.current!.querySelectorAll("input")];
    const at = inputs.indexOf(document.activeElement as HTMLInputElement);
    inputs[Math.max(0, Math.min(inputs.length - 1, at + step))]?.focus();
  }

  return (
    <div
      ref={box}
      id={id}
      role="dialog"
      aria-labelledby={labelId}
      tabIndex={-1}
      onKeyDown={move}
      className="surface-light absolute inset-x-0 top-full z-10 mt-2 flex flex-col gap-2 rounded-tile p-3 shadow-panel"
    >
      <TextInput
        type="search"
        aria-label={kitTexts.search}
        placeholder={kitTexts.search}
        autoComplete="off"
        value={typed}
        onChange={(event) => setTyped(event.target.value)}
      />
      <ul className="max-h-[min(17rem,45dvh)] overflow-y-auto overscroll-contain">
        {found.map((name) => (
          <li key={name} className="rounded-field px-2 py-0.5 hover:bg-primary-tint">
            <Checkbox
              label={<Option name={name} colour={colours?.[name]} />}
              checked={picked.includes(name)}
              onChange={(event) =>
                onPick(
                  event.target.checked
                    ? [...picked, name]
                    : picked.filter((other) => other !== name),
                )
              }
            />
          </li>
        ))}
      </ul>
      {/* Always there, so that a screen reader is told when it gets its words */}
      <p role="status" className="px-2 text-muted empty:sr-only">
        {found.length === 0 && kitTexts.noMatch}
      </p>
      <div className="flex justify-end border-t border-border pt-2">
        <Button
          variant="quiet"
          // Not `disabled`, which would take the keyboard focus off it
          aria-disabled={picked.length === 0}
          onClick={() => picked.length > 0 && onPick([])}
        >
          {kitTexts.clearAll}
        </Button>
      </div>
    </div>
  );
}
