import { Button, Message, PageLayout, Panel, SectionTitle, type TilePageProps } from "@skali/kit";
import { useEffect, useState } from "react";
import { dayName } from "../schedule";
import { PostRows, type Post } from "./PostRows";

interface Weekend {
  saturday: string;
  sunday: string;
}

/** The weekend the post is about, and on Generate its home games. */
export function WeekendPostPage({ client, moduleId }: TilePageProps) {
  const [weekend, setWeekend] = useState<Weekend | null>(null);
  const [failed, setFailed] = useState(false);
  const [post, setPost] = useState<Post | null>(null);
  const [unticked, setUnticked] = useState<ReadonlySet<string>>(new Set());
  const [reading, setReading] = useState(false);
  const [unread, setUnread] = useState(false);

  useEffect(() => {
    client
      .readModule<Weekend>(moduleId, "/weekend-post/weekend")
      .then(setWeekend, () => setFailed(true));
  }, [client, moduleId]);

  async function generate() {
    setUnread(false);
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

  function tick(id: string, ticked: boolean) {
    const next = new Set(unticked);
    if (ticked) next.delete(id);
    else next.add(id);
    setUnticked(next);
  }

  return (
    <PageLayout title="Weekend post">
      <div className="flex max-w-2xl flex-col gap-4">
        {failed && (
          <Message>The weekend could not be loaded. Reload the page to try again.</Message>
        )}
        {weekend && (
          <Panel>
            <SectionTitle as="h2">The post is about</SectionTitle>
            <ul className="font-display text-2xl">
              <li>{dayName(weekend.saturday)}</li>
              <li>{dayName(weekend.sunday)}</li>
            </ul>
            <div className="mt-4">
              <Button
                variant="accent"
                aria-disabled={reading}
                onClick={() => !reading && void generate()}
              >
                Generate
              </Button>
            </div>
          </Panel>
        )}
        {unread && <Message>The games could not be read. Press Generate to try again.</Message>}
        {post && <PostRows post={post} unticked={unticked} onTick={tick} />}
      </div>
    </PageLayout>
  );
}
