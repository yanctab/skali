import { buttonClass, Message, PictureFrame, SectionTitle } from "@skali/kit";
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
    return <p className="text-muted">{calendarTexts.noBackground}</p>;
  }
  return <Message>{said(reason, game, side)}</Message>;
}

function said(reason: string | null, game?: string | null, side?: Side | null) {
  if (reason === "too_many_games_for_area") {
    return calendarTexts.pictureTooMany;
  }
  if (reason === "row_too_wide_for_area") {
    const tooWide =
      side === "home" ? calendarTexts.pictureTooWideHome : calendarTexts.pictureTooWideAway;
    return tooWide(game ?? "");
  }
  return calendarTexts.pictureNotDrawn;
}

/** The picture of the ticked games, to download, or why there is none. */
export function Picture({ png, reason, game, side }: PictureProps) {
  const source = png && `data:image/png;base64,${png}`;
  return (
    <section className="flex flex-col gap-3">
      <SectionTitle as="h3">{calendarTexts.pictureTitle}</SectionTitle>
      {source ? (
        <div className="flex flex-col items-start gap-3">
          <PictureFrame>
            <img src={source} alt={calendarTexts.pictureAlt} />
          </PictureFrame>
          <a
            href={source}
            download="weekend-post.png"
            className={`${buttonClass("primary", "md")} no-underline`}
          >
            {calendarTexts.downloadPicture}
          </a>
        </div>
      ) : (
        <Missing reason={reason} game={game} side={side} />
      )}
    </section>
  );
}
