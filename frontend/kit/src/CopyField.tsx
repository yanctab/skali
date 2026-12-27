import { useRef, useState, type ReactNode } from "react";
import { Button } from "./Button";
import { fieldClass } from "./control";
import { kitTexts } from "./texts";

interface CopyFieldProps {
  label: string;
  /** Shown to be copied; it cannot be edited. */
  value: string;
  /** What to know about the value. */
  note?: ReactNode;
}

/** One of the button's words; the unseen one keeps its room and is not read out. */
const word = (shown: boolean) => (shown ? "[grid-area:1/1]" : "[grid-area:1/1] invisible");

/** A value to pass on: read only, with a button that copies it. */
export function CopyField({ label, value, note }: CopyFieldProps) {
  const input = useRef<HTMLInputElement>(null);
  // The value last copied, so that a new one is not said to be copied
  const [copied, setCopied] = useState<string>();

  async function copy() {
    // Selected first: where the browser gives no clipboard, it is copied by hand
    input.current?.select();
    try {
      await navigator.clipboard.writeText(value);
      setCopied(value);
    } catch {
      // Not copied, and the button does not say so
    }
  }

  return (
    <div className="flex flex-col gap-1.5">
      <div className="flex items-end gap-2">
        <label className="flex min-w-0 flex-1 flex-col gap-1.5">
          <span className="font-[650]">{label}</span>
          <input
            ref={input}
            readOnly
            value={value}
            onFocus={(e) => e.target.select()}
            className={`w-full ${fieldClass}`}
          />
        </label>
        <Button onClick={() => void copy()}>
          {/* Both words in one cell, so that the button is as wide with either */}
          <span className="grid justify-items-center">
            <span className={word(copied !== value)}>{kitTexts.copy}</span>
            <span className={word(copied === value)}>{kitTexts.copied}</span>
          </span>
        </Button>
      </div>
      {note && <p className="text-sm text-muted">{note}</p>}
    </div>
  );
}
