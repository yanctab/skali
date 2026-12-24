import { ApiError, type Client } from "@skali/client";
import { Badge, type TilePageProps } from "@skali/kit";
import { useEffect, useState } from "react";
import { refusalText, type Look } from "./Look";

const PREVIEW = "/admin/weekend-post/preview";

/** Why the server drew no picture, by its reason. */
const undrawn: Record<string, string> = {
  no_background: "No background yet. Upload one above to see the preview.",
  too_many_games_for_area: "The made-up games do not fit the area. Make it bigger.",
  render_failed: "The preview could not be drawn. Upload the background again.",
};

interface Drawn {
  /** The picture, or null when there is none. */
  image: string | null;
  problem: string | null;
  /** Whether the picture, and so the background, is not square. */
  stretched: boolean;
}

/** Whether a PNG in base64 is not square, by the width and height in its header. */
function notSquare(png: string) {
  const header = atob(png.slice(0, 32));
  return header.slice(16, 20) !== header.slice(20, 24);
}

/** The made-up games drawn with a look that need not be saved. */
export async function drawPreview(client: Client, moduleId: string, look: Look): Promise<Drawn> {
  const answer = await client.postModule<{
    png_base64: string | null;
    picture_refused: string | null;
  }>(moduleId, PREVIEW, look);
  return {
    image: answer.png_base64 && `data:image/png;base64,${answer.png_base64}`,
    problem: undrawn[answer.picture_refused ?? ""] ?? null,
    stretched: !!answer.png_base64 && notSquare(answer.png_base64),
  };
}

/** The picture, with the list area outlined on it. */
export function PreviewView({ look, image, problem, stretched }: Drawn & { look: Look }) {
  const percent = (value: Look["area_left"]) => `${Number(value)}%`;
  return (
    <div className="flex flex-col gap-3">
      <p role="status" className={stretched && look.auto_adjust ? "" : "sr-only"}>
        {stretched && look.auto_adjust && (
          <>
            <Badge tone="accent">Check the background</Badge> The background is not square, so the
            standard layout is stretched. Upload a square one.
          </>
        )}
      </p>
      {image && (
        <div className="relative self-start overflow-hidden rounded-2xl border border-border">
          <img src={image} alt="Preview with made-up games" className="block max-w-full" />
          {/* Two lines, so that one of them shows on any background */}
          <div
            aria-hidden
            className="pointer-events-none absolute border-2 border-dashed border-accent ring-1 ring-hero"
            style={{
              left: percent(look.area_left),
              top: percent(look.area_top),
              width: percent(look.area_width),
              height: percent(look.area_height),
            }}
          />
        </div>
      )}
      <p role="status" className={problem ? "text-muted" : "sr-only"}>
        {problem}
      </p>
    </div>
  );
}

interface PreviewProps extends Pick<TilePageProps, "client" | "moduleId"> {
  look: Look;
  /** Changes when the background does. */
  background: number;
}

export function Preview({ client, moduleId, look, background }: PreviewProps) {
  const [drawn, setDrawn] = useState<Drawn>({
    image: null,
    problem: "Drawing the preview…",
    stretched: false,
  });

  useEffect(() => {
    let outdated = false;
    // Not at every key: drawing takes a while
    const waiting = setTimeout(() => {
      drawPreview(client, moduleId, look).then(
        (next) => {
          if (!outdated) setDrawn(next);
        },
        (error) => {
          if (outdated) return;
          const reason = error instanceof ApiError ? error.reason : null;
          const problem = refusalText(reason) ?? "Could not draw the preview. Try again.";
          // The last picture stays, with why it is not the look written
          setDrawn((last) => ({ ...last, problem }));
        },
      );
    }, 400);
    return () => {
      outdated = true;
      clearTimeout(waiting);
    };
  }, [client, moduleId, look, background]);

  return <PreviewView look={look} {...drawn} />;
}
