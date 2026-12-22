import { CopyField } from "@skali/kit";

/** A link the server has just made. It is kept nowhere, so this is the one chance to copy it. */
export function SetupLink({ email, link }: { email: string; link: string }) {
  return (
    <CopyField
      label={`Setup link for ${email}`}
      value={link}
      note="This link is shown only once. Copy it now and pass it to the person."
    />
  );
}
