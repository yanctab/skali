import { ApiError, type Client } from "@skali/client";
import { Badge, FormField, Hint, PictureFrame, Select, type TilePageProps } from "@skali/kit";
import { useEffect, useState } from "react";
import { calendarTexts } from "../texts";
import { refusalText, type Look } from "./Look";

const PREVIEW = "/admin/weekend-post/preview";

/** Why the server drew no picture, by its reason. */
const undrawn: Record<string, () => string> = {
  no_background: () => calendarTexts.previewNoBackground,
  too_many_games_for_area: () => calendarTexts.previewTooMany,
  row_too_wide_for_area: () => calendarTexts.previewTooWide,
  render_failed: () => calendarTexts.previewNotDrawn,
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

/** How many made-up games the preview can draw, and how many it starts with. */
const MOST = 12;
const USUAL = 5;

/** The made-up games drawn with a look that need not be saved. */
export async function drawPreview(
  client: Client,
  moduleId: string,
  look: Look,
  games = USUAL,
): Promise<Drawn> {
  const answer = await client.postModule<{
    png_base64: string | null;
    picture_refused: string | null;
  }>(moduleId, PREVIEW, { ...look, games });
  return {
    image: answer.png_base64 && `data:image/png;base64,${answer.png_base64}`,
    problem: undrawn[answer.picture_refused ?? ""]?.() ?? null,
    stretched: !!answer.png_base64 && notSquare(answer.png_base64),
  };
}

/** The areas of the standard layout, as `post/auto.rs` of the backend has them. */
const standard = [
  { area_left: 54, area_top: 20, area_width: 42, area_height: 64 },
  { area_left: 44, area_top: 10, area_width: 52, area_height: 80 },
];

/** The picture, with where the list goes outlined on it. */
export function PreviewView({ look, image, problem, stretched }: Drawn & { look: Look }) {
  const percent = (value: Look["area_left"]) => `${Number(value)}%`;
  const areas = look.auto_adjust ? standard : [look];
  return (
    // The texts as wide as the picture, so that they read as about it
    <div className="flex max-w-md flex-col gap-3">
      <p role="status" className={stretched && look.auto_adjust ? "" : "sr-only"}>
        {stretched && look.auto_adjust && (
          <>
            <Badge tone="accent">{calendarTexts.checkBackground}</Badge> {calendarTexts.notSquare}
          </>
        )}
      </p>
      {image && (
        <PictureFrame>
          <img src={image} alt={calendarTexts.previewAlt} className="w-full" />
          {/* Two lines, so that one of them shows on any background */}
          {areas.map((area, at) => (
            <div
              key={at}
              aria-hidden
              className="pointer-events-none absolute border-2 border-dashed border-accent ring-1 ring-hero"
              style={{
                left: percent(area.area_left),
                top: percent(area.area_top),
                width: percent(area.area_width),
                height: percent(area.area_height),
              }}
            />
          ))}
        </PictureFrame>
      )}
      {image && look.auto_adjust && <Hint>{calendarTexts.dashedLines}</Hint>}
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
    problem: calendarTexts.previewDrawing,
    stretched: false,
  });

  const [games, setGames] = useState(USUAL);

  useEffect(() => {
    let outdated = false;
    // Not at every key: drawing takes a while
    const waiting = setTimeout(() => {
      drawPreview(client, moduleId, look, games).then(
        (next) => {
          if (!outdated) setDrawn(next);
        },
        (error) => {
          if (outdated) return;
          const reason = error instanceof ApiError ? error.reason : null;
          const problem = refusalText(reason) ?? calendarTexts.previewFailed;
          // The last picture stays, with why it is not the look written
          setDrawn((last) => ({ ...last, problem }));
        },
      );
    }, 400);
    return () => {
      outdated = true;
      clearTimeout(waiting);
    };
  }, [client, moduleId, look, background, games]);

  return (
    <div className="flex flex-col gap-3">
      <div className="max-w-40">
        <FormField label={calendarTexts.madeUpGames}>
          <Select value={games} onChange={(event) => setGames(Number(event.target.value))}>
            {Array.from({ length: MOST }, (_, at) => at + 1).map((count) => (
              <option key={count} value={count}>
                {count}
              </option>
            ))}
          </Select>
        </FormField>
      </div>
      <PreviewView look={look} {...drawn} />
    </div>
  );
}
