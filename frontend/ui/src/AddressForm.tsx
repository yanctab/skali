import { Box, Button, FormField, TextInput } from "@skali/kit";
import { useState, type FormEvent } from "react";
import { usersTexts } from "./texts/users";

interface AddressFormProps {
  /** The address to correct; empty to add one. */
  email: string;
  waiting: boolean;
  /** `form` goes away when the address is taken. */
  onSubmit: (email: string, form: HTMLFormElement) => void;
  onCancel: () => void;
}

/** Asks for the address a user is to be invited at. */
export function AddressForm({ email, waiting, onSubmit, onCancel }: AddressFormProps) {
  const [value, setValue] = useState(email);

  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    onSubmit(value, event.currentTarget);
  }

  return (
    <Box>
      <form onSubmit={submit} className="flex flex-col gap-3">
        <FormField label={usersTexts.email}>
          <TextInput
            type="email"
            required
            autoFocus
            value={value}
            onChange={(e) => setValue(e.target.value)}
          />
        </FormField>
        <div className="flex flex-wrap gap-2">
          <Button type="submit" aria-disabled={waiting}>
            {usersTexts.invite}
          </Button>
          <Button variant="quiet" onClick={onCancel}>
            {usersTexts.cancel}
          </Button>
        </div>
      </form>
    </Box>
  );
}
