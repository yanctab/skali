import { Button, CopyField, Panel } from "@skali/kit";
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
      <Panel>
        <CopyField
          label={`Setup link for ${email}`}
          value={link}
          note="This link is shown only once. Copy it now and pass it to the person."
        />
        <div>
          <Button
            variant="quiet"
            size="sm"
            aria-label={`Dismiss the link for ${email}`}
            onClick={onDismiss}
          >
            Dismiss
          </Button>
        </div>
      </Panel>
    </Reveal>
  );
}
