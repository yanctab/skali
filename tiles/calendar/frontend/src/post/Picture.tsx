import { buttonClass, Message, Panel, PictureFrame, SectionTitle } from "@skali/kit";

interface PictureProps {
  /** The PNG in base64; null when there is none. */
  png: string | null;
  /** Why there is none, by the server's reason. */
  reason: string | null;
  /** The game whose row is too wide for the area. */
  game?: string | null;
}

/** What stands in place of the picture, by the server's reason. */
function Missing({ reason, game }: Pick<PictureProps, "reason" | "game">) {
  if (reason === "no_background") {
    return (
      <p className="text-muted">
        No background uploaded yet. An admin needs to upload one on the Post picture tab of Calendar
        settings.
      </p>
    );
  }
  return <Message>{said(reason, game)}</Message>;
}

function said(reason: string | null, game?: string | null) {
  if (reason === "too_many_games_for_area") {
    return "Too many games for the area: untick some or make the area bigger.";
  }
  if (reason === "row_too_wide_for_area") {
    return `The text of ${game} is too wide for the area. Untick the game, make the area wider (with Adjust to the number of games off), choose a narrower font, or leave the club's name off the team with the source's Team suffix.`;
  }
  return "The picture could not be drawn.";
}

/** The picture of the ticked games, to download, or why there is none. */
export function Picture({ png, reason, game }: PictureProps) {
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
        <Missing reason={reason} game={game} />
      )}
    </Panel>
  );
}
