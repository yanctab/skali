import { buttonClass, Message, Panel, PictureFrame, SectionTitle } from "@skali/kit";
import { calendarTexts } from "../texts";
import type { Side } from "./PostRows";

interface PictureProps {
  /** The PNG in base64; null when there is none. */
  png: string | null;
  /** Why there is none, by the server's reason. */
  reason: string | null;
  /** The game whose row is too wide for the area. */
  game?: string | null;
  /** Which of its names is too wide. */
  side?: Side | null;
}

/** What stands in place of the picture, by the server's reason. */
function Missing({ reason, game, side }: Omit<PictureProps, "png">) {
  if (reason === "no_background") {
    return (
      <p className="text-muted">
        No background uploaded yet. An admin needs to upload one on the Post picture tab of Calendar
        settings.
      </p>
    );
  }
  return <Message>{said(reason, game, side)}</Message>;
}

function said(reason: string | null, game?: string | null, side?: Side | null) {
  if (reason === "too_many_games_for_area") {
    return "Too many games for the area: untick some or make the area bigger.";
  }
  if (reason === "row_too_wide_for_area") {
    const tooWide =
      side === "home" ? calendarTexts.pictureTooWideHome : calendarTexts.pictureTooWideAway;
    return tooWide(game ?? "");
  }
  return "The picture could not be drawn.";
}

/** The picture of the ticked games, to download, or why there is none. */
export function Picture({ png, reason, game, side }: PictureProps) {
  const source = png && `data:image/png;base64,${png}`;
  return (
    <Panel>
      <SectionTitle as="h2">Picture</SectionTitle>
      {source ? (
        <div className="flex flex-col items-start gap-3">
          <PictureFrame>
            <img src={source} alt="The ticked games drawn on the background" />
          </PictureFrame>
          <a
            href={source}
            download="weekend-post.png"
            className={`${buttonClass("primary", "md")} no-underline`}
          >
            Download PNG
          </a>
        </div>
      ) : (
        <Missing reason={reason} game={game} side={side} />
      )}
    </Panel>
  );
}
