import { Button, Message, Palette, Panel, SectionTitle, type TilePageProps } from "@skali/kit";
import { useEffect, useState, type FormEvent } from "react";
import { LOOK, LookFields, saveLook, type Look } from "./Look";
import { LookSaved } from "./LookSaved";
import { Preview } from "./Preview";

interface LookSectionProps extends Pick<TilePageProps, "client" | "moduleId"> {
  /** Changes when the background does. */
  background: number;
}

/** How the picture of the weekend post looks. */
export function LookSection({ client, moduleId, background }: LookSectionProps) {
  const [look, setLook] = useState<Look | null>(null);
  const [saving, setSaving] = useState(false);
  // Set once the look is saved
  const [saved, setSaved] = useState<{ sample: string | null } | null>(null);
  const [refused, setRefused] = useState<string | null>(null);
  const [failed, setFailed] = useState<string | null>(null);

  useEffect(() => {
    client
      .readModule<Look>(moduleId, LOOK)
      .then(setLook, () =>
        setFailed("The look could not be loaded. Reload the page to try again."),
      );
  }, [client, moduleId]);

  async function save(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!look) return;
    setSaved(null);
    setRefused(null);
    setFailed(null);
    setSaving(true);
    try {
      const { refused, sample } = await saveLook(client, moduleId, look);
      setRefused(refused);
      if (!refused) setSaved({ sample });
    } catch {
      setFailed("Could not save the look. Try again.");
    }
    setSaving(false);
  }

  return (
    <Panel>
      <SectionTitle icon={<Palette size={20} />}>Look</SectionTitle>
      {/* Not before it is read: saving empty fields would replace it */}
      {look ? (
        <div className="flex flex-col gap-6">
          {/* Above the fields, so that it is seen while they are changed */}
          <Preview client={client} moduleId={moduleId} look={look} background={background} />
          {/* The server says what is wrong, at the field */}
          <form noValidate onSubmit={save} className="flex flex-col items-start gap-6">
            <div className="self-stretch">
              <LookFields
                look={look}
                refused={refused}
                onChange={(written) => {
                  setLook(written);
                  setSaved(null);
                }}
              />
            </div>
            {refused && <Message>Nothing was saved. Correct the field marked above.</Message>}
            {failed && <Message>{failed}</Message>}
            <Button type="submit" disabled={saving}>
              Save look
            </Button>
            {saved && <LookSaved sample={saved.sample} />}
          </form>
        </div>
      ) : (
        failed && <Message>{failed}</Message>
      )}
    </Panel>
  );
}
