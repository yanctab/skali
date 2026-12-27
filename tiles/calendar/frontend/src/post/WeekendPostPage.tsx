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
import { PostRows, type Post, type ShortNames, type Side } from "./PostRows";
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
  const [names, setNames] = useState<ShortNames>({});
  const [refused, setRefused] = useState<{ row: string; side: Side } | null>(null);

  useEffect(() => {
    client
      .readModule<Weekend>(moduleId, "/weekend-post/weekend")
      .then(setWeekend, () => setFailed(true));
  }, [client, moduleId]);

  // Written anew for each read of the games, each tick and each name
  useEffect(() => {
    if (!post) return;
    // A later tick or name overtakes the answer to an earlier one
    let overtaken = false;
    setUnwritten(false);
    writeText(client, moduleId, post, unticked, names).then(
      (answer) => {
        if (overtaken) return;
        if (answer !== "rows_changed") {
          setText(answer?.text ?? null);
          setPicture(
            answer && {
              png: answer.png_base64,
              reason: answer.picture_refused,
              game: answer.picture_refused_game,
              side: answer.picture_refused_side,
            },
          );
          const { picture_refused_row: row, picture_refused_side: side } = answer ?? {};
          setRefused(row && side ? { row, side } : null);
          return;
        }
        setChanged(true);
        void read();
      },
      () => {
        if (overtaken) return;
        setText(null);
        setPicture(null);
        setRefused(null);
        setUnwritten(true);
      },
    );
    return () => {
      overtaken = true;
    };
  }, [client, moduleId, post, unticked, names]);

  async function read() {
    setUnread(false);
    setText(null);
    setPicture(null);
    setRefused(null);
    setReading(true);
    try {
      setPost(await client.readModule<Post>(moduleId, "/weekend-post"));
      // Read anew, every game is ticked and has its full names
      setUnticked(new Set());
      setNames({});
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

  function rename(id: string, side: Side, name: string | null) {
    if ((names[id]?.[side] ?? null) === name) return;
    const row = { ...names[id] };
    if (name === null) delete row[side];
    else row[side] = name;
    setNames({ ...names, [id]: row });
    // Of the picture before this name, until the next one is drawn
    setRefused(null);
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
        {post && (
          <PostRows
            post={post}
            unticked={unticked}
            onTick={tick}
            names={names}
            refused={refused}
            onName={rename}
          />
        )}
        {unwritten && (
          <Message>The text could not be written. Press Generate to try again.</Message>
        )}
        {text !== null && <PostText text={text} onText={setText} />}
        {picture && <Picture {...picture} />}
      </div>
    </PageLayout>
  );
}
