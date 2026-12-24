import { buttonClass, Message, Panel, SectionTitle } from "@skali/kit";

interface PictureProps {
  /** The PNG in base64; null when there is none. */
  png: string | null;
  /** Why there is none, by the server's reason. */
  reason: string | null;
}

/** The picture of the ticked games, to download, or why there is none. */
export function Picture({ png, reason }: PictureProps) {
  if (reason === "too_many_games_for_area") {
    return <Message>Too many games for the area: untick some or make the area bigger.</Message>;
  }
  const source = png && `data:image/png;base64,${png}`;
  return (
    <Panel>
      <SectionTitle as="h2">Picture</SectionTitle>
      {source ? (
        <div className="flex flex-col items-start gap-3">
          <img
            src={source}
            alt="The ticked games drawn on the background"
            className="h-auto max-w-full rounded-2xl border border-border"
          />
          <a
            href={source}
            download="weekend-post.png"
            className={`${buttonClass("primary", "md")} no-underline`}
          >
            Download PNG
          </a>
        </div>
      ) : (
        <p className="text-muted">
          No background to draw the games on. An admin needs to upload one on the Weekend post tab
          of Games settings.
        </p>
      )}
    </Panel>
  );
}
