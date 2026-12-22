import type { ReactNode } from "react";

interface FormFieldProps {
  label: string;
  /** What is wrong with the value, if anything. */
  error?: string;
  children: ReactNode;
}

/** An input under its label. */
export function FormField({ label, error, children }: FormFieldProps) {
  return (
    <div>
      <label className="flex flex-col gap-1">
        <span className="font-semibold">{label}</span>
        {children}
      </label>
      {error && <p className="mt-1 text-sm text-danger">{error}</p>}
    </div>
  );
}
