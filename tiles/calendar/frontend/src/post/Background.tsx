import { ApiError, type Client } from "@skali/client";
import {
  FormField,
  ImageIcon,
  Message,
  Panel,
  PictureFrame,
  SectionTitle,
  TextInput,
  type TilePageProps,
} from "@skali/kit";
import { useState, type ChangeEvent } from "react";

const path = "/admin/weekend-post/background";
const types = ["image/png", "image/webp", "image/jpeg"];
const maxBytes = 5 * 1024 * 1024;

/** Why a picture is refused, by the server's reason. */
const refusals: Record<string, string> = {
  unsupported_image: "That file is not a PNG, WebP or JPEG picture. Choose another one.",
  image_too_large: "That picture is over 5 MB. Choose a smaller one.",
};

/** Sends the picture unless the server would refuse it; why it was not stored, or null. */
export async function upload(client: Client, moduleId: string, file: Blob): Promise<string | null> {
  // The server looks at the content and has the last word
  if (!types.includes(file.type)) return refusals.unsupported_image!;
  if (file.size > maxBytes) return refusals.image_too_large!;
  try {
    await client.writeModule(moduleId, "POST", path, file);
    return null;
  } catch (error) {
    const reason = error instanceof ApiError ? error.reason : null;
    return refusals[reason ?? ""] ?? "Could not upload the picture. Try again.";
  }
}

/** The picture the weekend post is drawn on. */
export function Background({
  client,
  moduleId,
  onUploaded,
}: Pick<TilePageProps, "client" | "moduleId"> & { onUploaded?: () => void }) {
  // Counts the uploads, so that the preview is fetched anew
  const [version, setVersion] = useState(0);
  const [missing, setMissing] = useState(false);
  const [refusal, setRefusal] = useState<string | null>(null);
  const [done, setDone] = useState("");
  const [waiting, setWaiting] = useState(false);

  async function choose(event: ChangeEvent<HTMLInputElement>) {
    const file = event.target.files?.[0];
    // So that the same file can be chosen again
    event.target.value = "";
    if (!file) return;
    setRefusal(null);
    setDone("");
    setWaiting(true);
    const refused = await upload(client, moduleId, file);
    setWaiting(false);
    if (refused) {
      setRefusal(refused);
      return;
    }
    setVersion((stored) => stored + 1);
    setMissing(false);
    setDone("Background uploaded.");
    onUploaded?.();
  }

  return (
    <Panel>
      <SectionTitle icon={<ImageIcon size={20} />}>Background</SectionTitle>
      <p>The picture the weekend's games are drawn on.</p>
      {missing ? (
        <p className="text-muted">No background yet. Upload one to draw the games on.</p>
      ) : (
        <PictureFrame>
          <img
            key={version}
            src={`/api/modules/${moduleId}${path}?v=${version}`}
            alt="The stored background"
            onError={() => setMissing(true)}
            className="max-h-64 max-w-full"
          />
        </PictureFrame>
      )}
      <FormField label="Upload a background" hint="PNG, WebP or JPEG, at most 5 MB.">
        <TextInput type="file" accept={types.join(",")} disabled={waiting} onChange={choose} />
      </FormField>
      {refusal && <Message>{refusal}</Message>}
      <p role="status">{done}</p>
    </Panel>
  );
}
