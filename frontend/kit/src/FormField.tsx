import { createContext, type ReactNode, useContext, useId } from "react";

/** What a `FormField` tells the control in it about itself. */
export const FieldContext = createContext<{
  "aria-labelledby"?: string;
  "aria-invalid"?: true;
  "aria-describedby"?: string;
}>({});

export function useField() {
  return useContext(FieldContext);
}

interface FormFieldProps {
  label: string;
  /** What helps to fill it in, such as the form of the value. */
  hint?: string;
  /** What is wrong with the value, if anything. */
  error?: string;
  children: ReactNode;
}

/** An input under its label, with its hint and error under it. */
export function FormField({ label, hint, error, children }: FormFieldProps) {
  const id = useId();
  // The label around a control also holds what a textarea or a select shows,
  // so the control is named by the words alone
  const labelId = `${id}label`;
  const hintId = hint ? `${id}hint` : undefined;
  const errorId = error ? `${id}error` : undefined;
  const describedBy = [hintId, errorId].filter(Boolean).join(" ") || undefined;
  return (
    <div>
      <label className="flex flex-col gap-1.5">
        <span id={labelId} className="font-[650]">
          {label}
        </span>
        <FieldContext
          value={{
            "aria-labelledby": labelId,
            "aria-invalid": error ? true : undefined,
            "aria-describedby": describedBy,
          }}
        >
          {children}
        </FieldContext>
      </label>
      {/* Outside the label: they describe the control and are not its name */}
      {hint && (
        <p id={hintId} className="mt-1.5 text-sm text-muted">
          {hint}
        </p>
      )}
      {error && (
        <p id={errorId} className="mt-1.5 text-sm font-semibold text-danger">
          {error}
        </p>
      )}
    </div>
  );
}
