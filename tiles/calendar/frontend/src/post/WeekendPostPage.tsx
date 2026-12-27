import {
  Button,
  KeyLines,
  Message,
  PageLayout,
  Panel,
  SectionTitle,
  type TilePageProps,
} from "@skali/kit";
import { type ComponentProps, useEffect, useState } from "react";
import { dayName } from "../schedule";
import { Picture } from "./Picture";
import { PostRows, type Post } from "./PostRows";
import { PostText, writeText } from "./PostText";
import { Sample } from "./Sample";

interface Weekend {
  saturday: string;
  sunday: string;
}

/** The weekend the post is about, and on Generate its home games and the text and picture. */
export function WeekendPostPage({ client, moduleId }: TilePageProps) {
  const [weekend, setWeekend] = useState<Weekend | null>(null);
  const [failed, setFailed] = useState(false);
  const [post, setPost] = useState<Post | null>(null);
  const [unticked, setUnticked] = useState<ReadonlySet<string>>(new Set());
  const [reading, setReading] = useState(false);
  const [unread, setUnread] = useState(false);
  const [text, setText] = useState<string | null>(null);
  const [picture, setPicture] = useState<ComponentProps<typeof Picture> | null>(null);
  const [unwritten, setUnwritten] = useState(false);
  const [changed, setChanged] = useState(false);

  useEffect(() => {
    client
      .readModule<Weekend>(moduleId, "/weekend-post/weekend")
      .then(setWeekend, () => setFailed(true));
  }, [client, moduleId]);

  // Written anew for each read of the games and each tick
  useEffect(() => {
    if (!post) return;
    // A later tick overtakes the answer to an earlier one
    let overtaken = false;
    setUnwritten(false);
    writeText(client, moduleId, post, unticked).then(
      (answer) => {
        if (overtaken) return;
        if (answer !== "rows_changed") {
          setText(answer?.text ?? null);
          setPicture(
            answer && {
              png: answer.png_base64,
              reason: answer.picture_refused,
              game: answer.picture_refused_game,
            },
          );
          return;
        }
        setChanged(true);
        void read();
      },
      () => {
        if (overtaken) return;
        setText(null);
        setPicture(null);
        setUnwritten(true);
      },
    );
    return () => {
      overtaken = true;
    };
  }, [client, moduleId, post, unticked]);

  async function read() {
    setUnread(false);
    setText(null);
    setPicture(null);
    setReading(true);
    try {
      setPost(await client.readModule<Post>(moduleId, "/weekend-post"));
      // Read anew, every game is ticked
      setUnticked(new Set());
    } catch {
      setPost(null);
      setUnread(true);
    }
    setReading(false);
  }

  function generate() {
    setChanged(false);
    void read();
  }

  function tick(id: string, ticked: boolean) {
    const next = new Set(unticked);
    if (ticked) next.delete(id);
    else next.add(id);
    setUnticked(next);
  }

  return (
    <PageLayout
      title="Weekend post"
      lead="The coming weekend's home games, as a text and a picture to post."
    >
      <div className="flex max-w-2xl flex-col gap-4">
        {failed && (
          <Message>The weekend could not be loaded. Reload the page to try again.</Message>
        )}
        {weekend && (
          <Panel>
            <SectionTitle as="h2">The post is about</SectionTitle>
            <KeyLines>
              <li>{dayName(weekend.saturday)}</li>
              <li>{dayName(weekend.sunday)}</li>
            </KeyLines>
            <div className="mt-4">
              <Button
                variant="accent"
                aria-disabled={reading}
                onClick={() => !reading && generate()}
              >
                Generate
              </Button>
            </div>
          </Panel>
        )}
        {unread && <Message>The games could not be read. Press Generate to try again.</Message>}
        {changed && (
          <p role="status">The games have changed, so the list was read again. Check the ticks.</p>
        )}
        {!post && <Sample moduleId={moduleId} />}
        {post && <PostRows post={post} unticked={unticked} onTick={tick} />}
        {unwritten && (
          <Message>The text could not be written. Press Generate to try again.</Message>
        )}
        {text !== null && <PostText text={text} onText={setText} />}
        {picture && <Picture {...picture} />}
      </div>
    </PageLayout>
  );
}
