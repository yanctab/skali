import { useRef, useState, type ReactNode } from "react";
import { Button } from "./Button";

interface CopyFieldProps {
  label: string;
  /** Shown to be copied; it cannot be edited. */
  value: string;
  /** What to know about the value. */
  note?: ReactNode;
}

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
    <div className="flex flex-col gap-1">
      <div className="flex items-end gap-2">
        <label className="flex min-w-0 flex-1 flex-col gap-1">
          <span className="font-semibold">{label}</span>
          <input
            ref={input}
            readOnly
            value={value}
            onFocus={(e) => e.target.select()}
            className="w-full rounded-md border border-text/30 bg-background px-3 py-2"
          />
        </label>
        <Button onClick={() => void copy()}>{copied === value ? "Copied" : "Copy"}</Button>
      </div>
      {note && <p className="text-sm text-text/70">{note}</p>}
    </div>
  );
}
