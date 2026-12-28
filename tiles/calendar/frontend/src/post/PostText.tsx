import { ApiError, type Client } from "@skali/client";
import { Button, FormField, TextArea } from "@skali/kit";
import { useRef, useState } from "react";
import { calendarTexts } from "../texts";
import type { Post, ShortNames, Side } from "./PostRows";

/** What `POST /weekend-post/render` answers. */
export interface Written {
  text: string;
  png_base64: string | null;
  /** Why there is no picture; null when there is one. */
  picture_refused: string | null;
  /** The game whose row is too wide for the area. */
  picture_refused_game?: string | null;
  /** The id of that row, and which of its names is to be shortened. */
  picture_refused_row?: string | null;
  picture_refused_side?: Side | null;
}

/** What is asked about: the ticked games, and the shorter names of those. */
export function askedFor(post: Post, unticked: ReadonlySet<string>, names: ShortNames = {}) {
  const rows = post.days
    .flatMap((day) => day.rows.map((row) => row.id))
    .filter((id) => !unticked.has(id));
  const short = Object.entries(names).filter(([id]) => rows.includes(id));
  return short.length > 0 ? { rows, names: Object.fromEntries(short) } : { rows };
}

/**
 * The server's text and picture for the ticked games, with the shorter names of
 * those; null when none is ticked,
 * and `rows_changed` when one of them is no longer a game of the weekend.
 */
export async function writeText(
  client: Client,
  moduleId: string,
  post: Post,
  unticked: ReadonlySet<string>,
  names: ShortNames = {},
): Promise<Written | "rows_changed" | null> {
  const body = askedFor(post, unticked, names);
  if (body.rows.length === 0) return null;
  try {
    return await client.postModule<Written>(moduleId, "/weekend-post/render", body);
  } catch (error) {
    if (error instanceof ApiError && error.reason === "rows_changed") return "rows_changed";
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
    <div className="flex flex-col items-start gap-3">
      <div className="self-stretch">
        <FormField label={calendarTexts.postText} hint={calendarTexts.postTextHint}>
          <TextArea
            ref={box}
            rows={Math.max(8, text.split("\n").length + 1)}
            value={text}
            onChange={(event) => onText(event.target.value)}
          />
        </FormField>
      </div>
      <Button onClick={() => void copy()}>
        {copied === text ? calendarTexts.copied : calendarTexts.copyText}
      </Button>
    </div>
  );
}
