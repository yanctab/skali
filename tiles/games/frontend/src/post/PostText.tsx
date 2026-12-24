import { ApiError, type Client } from "@skali/client";
import { Button, FormField, Panel, TextArea } from "@skali/kit";
import { useRef, useState } from "react";
import type { Post } from "./PostRows";

/** What `POST /weekend-post/render` answers. */
export interface Written {
  text: string;
  png_base64: string | null;
  picture_reason: string | null;
}

/** The refusals of a render that the page can act on. */
const refusals = ["rows_changed", "too_many_games_for_area"] as const;

/**
 * The server's text and picture for the ticked games; null when none is ticked,
 * `rows_changed` when one of them is no longer a game of the weekend, and
 * `too_many_games_for_area` when the list does not fit the picture.
 */
export async function writeText(
  client: Client,
  moduleId: string,
  post: Post,
  unticked: ReadonlySet<string>,
): Promise<Written | (typeof refusals)[number] | null> {
  const rows = post.days
    .flatMap((day) => day.rows.map((row) => row.id))
    .filter((id) => !unticked.has(id));
  if (rows.length === 0) return null;
  try {
    return await client.postModule<Written>(moduleId, "/weekend-post/render", { rows });
  } catch (error) {
    const reason = error instanceof ApiError ? error.reason : null;
    const refusal = refusals.find((known) => known === reason);
    if (refusal) return refusal;
    throw error;
  }
}

/** The text of the post, to change by hand and copy. */
export function PostText({ text, onText }: { text: string; onText: (text: string) => void }) {
  const box = useRef<HTMLTextAreaElement>(null);
  // The text last copied, so that a changed one is not said to be copied
  const [copied, setCopied] = useState<string>();

  async function copy() {
    // Selected first: where the browser gives no clipboard, it is copied by hand
    box.current?.select();
    try {
      await navigator.clipboard.writeText(text);
      setCopied(text);
    } catch {
      // Not copied, and the button does not say so
    }
  }

  return (
    <Panel>
      <div className="flex flex-col items-start gap-3">
        <div className="self-stretch">
          <FormField
            label="Post text"
            hint="Change it as you like, then copy it. Your changes are not saved, and ticking a game writes the text anew."
          >
            <TextArea
              ref={box}
              rows={Math.max(8, text.split("\n").length + 1)}
              value={text}
              onChange={(event) => onText(event.target.value)}
            />
          </FormField>
        </div>
        <Button onClick={() => void copy()}>{copied === text ? "Copied" : "Copy"}</Button>
      </div>
    </Panel>
  );
}
