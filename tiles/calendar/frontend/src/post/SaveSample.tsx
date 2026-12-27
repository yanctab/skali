import { ApiError, type Client } from "@skali/client";
import { Button, Eye, Message, Panel, SectionTitle, type TilePageProps } from "@skali/kit";
import { useState } from "react";

/** Why no sample was saved, by the server's reason. */
const refusals: Record<string, string> = {
  no_background: "No background yet. Upload one above, then save the sample.",
  too_many_games_for_area:
    "The made-up games do not fit the area. Make it bigger and save the look.",
  row_too_wide_for_area:
    "A made-up game is too wide for the area. Make it wider and save the look.",
  render_failed: "The sample could not be drawn. Upload the background again.",
};

/** Draws the saved look as the sample; why none was saved, or null. */
export async function saveSample(client: Client, moduleId: string): Promise<string | null> {
  try {
    await client.writeModule(moduleId, "POST", "/admin/weekend-post/sample");
    return null;
  } catch (error) {
    const reason = error instanceof ApiError ? error.reason : null;
    return refusals[reason ?? ""] ?? "Could not save the sample. Try again.";
  }
}

/** Saves the sample the weekend post page shows. */
export function SaveSample({ client, moduleId }: Pick<TilePageProps, "client" | "moduleId">) {
  const [saving, setSaving] = useState(false);
  const [said, setSaid] = useState("");
  const [failed, setFailed] = useState<string | null>(null);

  async function save() {
    setSaid("");
    setFailed(null);
    setSaving(true);
    const why = await saveSample(client, moduleId);
    setFailed(why);
    if (!why) setSaid("Sample saved.");
    setSaving(false);
  }

  return (
    <Panel>
      <SectionTitle icon={<Eye size={20} />}>Sample</SectionTitle>
      <p>
        Shown on the Weekend post page before Generate. It is drawn with the saved look and made-up
        games.
      </p>
      <div className="mt-4 flex flex-col items-start gap-3">
        <Button aria-disabled={saving} onClick={() => !saving && save()}>
          Save as sample
        </Button>
        {failed && <Message>{failed}</Message>}
        <p role="status" className={said ? "" : "sr-only"}>
          {said}
        </p>
      </div>
    </Panel>
  );
}
