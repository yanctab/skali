import { Button, CopyField } from "@skali/kit";
import { Reveal } from "./Reveal";

export interface NewLink {
  userId: number;
  email: string;
  link: string;
}

type SetupLinkProps = Omit<NewLink, "userId"> & { onDismiss: () => void };

/** A link the server has just made. It is kept nowhere, so this is the one chance to copy it. */
export function SetupLink({ email, link, onDismiss }: SetupLinkProps) {
  return (
    <Reveal>
      <div className="flex flex-col items-start gap-2 rounded-lg border border-text/15 bg-surface p-4">
        <div className="self-stretch">
          <CopyField
            label={`Setup link for ${email}`}
            value={link}
            note="This link is shown only once. Copy it now and pass it to the person."
          />
        </div>
        <Button variant="outline" aria-label={`Dismiss the link for ${email}`} onClick={onDismiss}>
          Dismiss
        </Button>
      </div>
    </Reveal>
  );
}
