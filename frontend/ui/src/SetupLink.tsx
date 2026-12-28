import { Button, CopyField, Panel } from "@skali/kit";
import { Reveal } from "./Reveal";
import { usersTexts } from "./texts/users";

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
          label={usersTexts.setupLink(email)}
          value={link}
          note={usersTexts.setupLinkNote}
        />
        <div>
          <Button
            variant="quiet"
            size="sm"
            aria-label={usersTexts.dismissLink(email)}
            onClick={onDismiss}
          >
            {usersTexts.dismiss}
          </Button>
        </div>
      </Panel>
    </Reveal>
  );
}
