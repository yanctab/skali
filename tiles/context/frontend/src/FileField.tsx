import { FormField, TextInput } from "@skali/kit";

interface FileFieldProps {
  label: string;
  hint: string;
  autoFocus?: boolean;
  /** A file is being read: no other one is taken, and the focus stays. */
  waiting: boolean;
  choose: (file: File) => void;
}

/** The field where a file for a document is chosen. */
export function FileField({ label, hint, autoFocus, waiting, choose }: FileFieldProps) {
  return (
    <FormField label={label} hint={hint}>
      <TextInput
        type="file"
        accept=".docx,.odt,.pdf,.md,.txt"
        autoFocus={autoFocus}
        aria-disabled={waiting}
        onChange={(event) => {
          const file = event.target.files?.[0];
          // So that the same file can be chosen again
          event.target.value = "";
          if (file) choose(file);
        }}
      />
    </FormField>
  );
}
